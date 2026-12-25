import { chmodSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { lintReport } from '../../../../../../shared/engine/report/test-support/written-report.mts';
import type { QualityAreaOptions } from '../../typed/area-types.mts';
import { JAVA_RULES_NOT_RUN_RULE, runCustomRules } from './custom-rules.mts';
import { typescriptRows, type Pass } from './engine-passes.mts';
import { listRules } from './rule-list.mts';

type Reply = { status?: number; stdout?: string; stderr?: string; out?: unknown };
type Behavior = { check?: Reply; test?: Reply; typescript?: Reply; java?: Reply };

const STUB = `#!${process.execPath}
const fs = require('node:fs');
const path = require('node:path');
const behavior = JSON.parse(fs.readFileSync(path.join(__dirname, 'behavior.json'), 'utf8'));
const args = process.argv.slice(2);
fs.appendFileSync(path.join(__dirname, 'calls.txt'), args.join(' ') + '\\n');
const key = { 'check-rules': 'check', 'test-rules': 'test', 'typescript-lint': 'typescript' }[args[0]] ?? 'java';
const reply = behavior[key] ?? {};
if (reply.out !== undefined) {
  const text = typeof reply.out === 'string' ? reply.out : JSON.stringify(reply.out);
  fs.writeFileSync(args[args.indexOf('--out') + 1], text);
}
process.stdout.write(reply.stdout ?? '');
process.stderr.write(reply.stderr ?? '');
process.exit(reply.status ?? 0);
`;

const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-custom-engine-'));
const stubDirectory = path.join(root, 'stub');
const stub = path.join(stubDirectory, 'nitpicker-engine');
const project = path.join(root, 'project');
const live = path.join(root, 'live');
const policyFile = path.join(root, 'policy.json');
mkdirSync(stubDirectory);
mkdirSync(path.join(project, 'src'), { recursive: true });
mkdirSync(path.join(project, 'rules'));
mkdirSync(path.join(live, 'rules'), { recursive: true });
writeFileSync(stub, STUB);
chmodSync(stub, 0o755);
writeFileSync(path.join(project, 'src', 'a.ts'), 'eval(x);\n');
writeFileSync(path.join(project, 'src', 'B.java'), 'class B {}\n');
writeFileSync(path.join(project, 'rules', 'a.yaml'), 'id: x\n');
writeFileSync(path.join(live, 'rules', 'a.yaml'), 'id: x\n');

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

function engine(behavior: Behavior): void {
  writeFileSync(path.join(stubDirectory, 'behavior.json'), JSON.stringify(behavior));
  writeFileSync(path.join(stubDirectory, 'calls.txt'), '');
}

function calls(): string[] {
  return readFileSync(path.join(stubDirectory, 'calls.txt'), 'utf8').trim().split('\n');
}

function policy(customRules: unknown): void {
  writeFileSync(policyFile, JSON.stringify({ customRules }));
}

function optionsFor(overrides: Partial<QualityAreaOptions> = {}): QualityAreaOptions {
  return {
    analyzerName: 'custom-rules',
    kind: 'custom-rules',
    projectRoot: project,
    projectPolicyRoot: project,
    policyRoot: project,
    toolRoot: project,
    liveProjectRoot: project,
    snapshot: 'head',
    legacyInventory: '',
    crapScoreLimit: 9,
    baselineRoot: undefined,
    baselineMovesFile: undefined,
    mutationScope: undefined,
    environment: { NITPICKER_ENGINE: stub, NITPICKER_POLICY: policyFile },
    ...overrides,
  };
}

const TS_RULE = { file: 'rules/a.yaml', id: 'no-eval', language: 'typescript', severity: 'error' };
const JAVA_RULE = { file: 'rules/b.yaml', id: 'no-b', language: 'java', severity: 'warning' };
const CHECKED = { stdout: `warming up\n${JSON.stringify([TS_RULE, JAVA_RULE])}\n` };

describe('running the custom rules through the engine', () => {
  it('runs nothing when the policy names no rule files', () => {
    policy({ sources: [] });
    expect(runCustomRules(optionsFor())).toEqual([]);
  });

  it('runs the typescript pass and leaves the java rules to the Java analyzer', () => {
    policy({ sources: ['rules'], languages: ['typescript', 'java'], javaAnalyzer: true });
    engine({
      check: CHECKED,
      typescript: { out: lintReport([['src/a.ts', 'custom/no-eval', 1, 1, 'no eval', 1, 5]]) },
      java: { status: 3 },
    });
    expect(
      runCustomRules(optionsFor()).map(({ path: file, rule, classification }) => [
        file,
        rule,
        classification,
      ]),
    ).toEqual([['src/a.ts', 'custom/no-eval', 'enforceable']]);
  });

  it('notes the java rules that did not run because the project disables the Java analyzer', () => {
    policy({ sources: ['rules'], languages: ['typescript', 'java'] });
    engine({ check: CHECKED, typescript: { out: lintReport([]) }, java: { status: 3 } });
    expect(runCustomRules(optionsFor())).toEqual([
      {
        tool: 'custom-rules',
        rule: JAVA_RULES_NOT_RUN_RULE,
        path: '.',
        identity: JAVA_RULES_NOT_RUN_RULE,
        message:
          'The java custom rules (no-b) run in the java analyzer, with the build classpath, and this ' +
          'project disables it, so they did not run.',
        classification: 'descriptive',
      },
    ]);
  });

  it('defaults to the typescript languages and skips a java pass without java rules', () => {
    policy({ sources: ['rules'] });
    engine({
      check: { stdout: `${JSON.stringify([TS_RULE])}\n` },
      typescript: { out: lintReport([]) },
    });
    expect(runCustomRules(optionsFor())).toEqual([]);
  });

  it('gives the typescript pass the compiler when the project has a tsconfig and a rule asks for types', () => {
    const tsconfig = path.join(project, 'tsconfig.json');
    writeFileSync(tsconfig, '{}');
    policy({ sources: ['rules'] });
    engine({
      check: { stdout: `${JSON.stringify([{ ...TS_RULE, types: true }])}\n` },
      typescript: { out: lintReport([]) },
    });
    runCustomRules(optionsFor());
    rmSync(tsconfig);
    expect(
      calls()
        .filter((call) => call.startsWith('typescript-lint'))
        .map((call) => call.split(' ').includes('--compiler')),
    ).toEqual([true]);
  });

  it('explains that the engine is missing', () => {
    policy({ sources: ['rules'] });
    expect(() =>
      runCustomRules(
        optionsFor({ environment: { NITPICKER_ENGINE: 'off', NITPICKER_POLICY: policyFile } }),
      ),
    ).toThrow(
      `nitpicker-engine is not available for ${process.platform}-${process.arch}, so these rule files did not run: rules/a.yaml`,
    );
  });

  it('names rule files that are missing from the snapshot', () => {
    policy({ sources: ['rules'] });
    expect(() =>
      runCustomRules(
        optionsFor({ liveProjectRoot: live, projectPolicyRoot: path.join(root, 'stub') }),
      ),
    ).toThrow(
      'these custom rule files are in the working tree but not in the snapshot being judged: rules/a.yaml.',
    );
  });
});

describe('listing and checking rules', () => {
  const request = { binary: stub, root: project, sources: ['rules'], languages: ['typescript'] };

  it('rejects rule files the engine finds problems in', () => {
    engine({ check: { status: 1, stdout: 'bad\n', stderr: 'worse\n' } });
    expect(() => listRules(request)).toThrow('the custom rule files have problems:\nbad\nworse');
  });

  it('rejects rules of a language the project does not run, naming unknown languages as is', () => {
    engine({ check: CHECKED });
    expect(() => listRules({ ...request, languages: ['java', 'cobol'] })).toThrow(
      'rules/a.yaml: rule no-eval is a typescript rule, and this project runs Java and cobol rules only',
    );
  });

  it('rejects rules with unknown labels', () => {
    engine({ check: { stdout: `${JSON.stringify([{ ...TS_RULE, labels: ['nonsense'] }])}\n` } });
    expect(() => listRules(request)).toThrow(
      /^the custom rule files have problems:\nrules\/a\.yaml: label "nonsense" of rule no-eval is none of /u,
    );
  });

  it('reports failing examples with the engine output, by exit status', () => {
    engine({
      check: { stdout: `${JSON.stringify([TS_RULE])}\n` },
      test: { status: 1, stdout: ' example failed \n', stderr: 'ignored' },
    });
    expect(() => listRules(request)).toThrow(
      'the custom rule examples do not hold:\nexample failed',
    );
    engine({
      check: { stdout: `${JSON.stringify([TS_RULE])}\n` },
      test: { status: 2, stdout: 'out ', stderr: 'crash' },
    });
    expect(() => listRules(request)).toThrow('the custom rule examples do not hold:\nout crash');
  });

  it('returns the rules when their examples hold', () => {
    engine({ check: { stdout: `${JSON.stringify([TS_RULE])}\n` } });
    expect(listRules(request)).toEqual([{ ...TS_RULE, labels: [], types: false }]);
    expect(calls()[1]).toBe('test-rules rules');
  });

  it('gives the examples the compiler, for the rules that ask for types', () => {
    engine({ check: { stdout: `${JSON.stringify([{ ...TS_RULE, types: true }])}\n` } });
    expect(listRules({ ...request, compiler: '/tsc' })).toEqual([
      { ...TS_RULE, labels: [], types: true },
    ]);
    expect(calls()[1]).toBe('test-rules --compiler /tsc rules');
  });
});

describe('the engine passes', () => {
  function passFor(rules: Pass['rules']): Pass {
    return {
      binary: stub,
      projectRoot: project,
      directory: stubDirectory,
      ruleSources: [path.join(project, 'rules')],
      rules,
    };
  }
  const RULE = {
    file: 'rules/a.yaml',
    id: 'no-eval',
    language: 'typescript',
    severity: 'error',
    labels: [],
    types: false,
  };

  it('skips the typescript pass without rules', () => {
    expect(typescriptRows(passFor([]), () => ['src/a.ts'])).toEqual([]);
  });

  it('gives the typescript pass the compiler only when a rule asks for types', () => {
    const types = { compiler: '/tsc', project: path.join(project, 'tsconfig.json') };
    engine({ typescript: { out: lintReport([]) } });
    typescriptRows({ ...passFor([RULE]), types }, () => ['src/a.ts']);
    expect(calls()[0]).not.toContain('--compiler');
    engine({ typescript: { out: lintReport([]) } });
    typescriptRows({ ...passFor([{ ...RULE, types: true }]), types }, () => ['src/a.ts']);
    expect(calls()[0]).toBe(
      [
        `typescript-lint --files ${path.join(stubDirectory, 'files.tsv')}`,
        `--custom-rules ${path.join(project, 'rules')} --rules custom/no-eval`,
        `--compiler /tsc --project ${types.project}`,
        `--out ${path.join(stubDirectory, 'findings.json')}`,
      ].join(' '),
    );
  });

  it('skips the typescript pass without files', () => {
    expect(typescriptRows(passFor([RULE]), () => [])).toEqual([]);
  });

  it('fails when the typescript pass fails', () => {
    engine({ typescript: { status: 2, stderr: ' boom \n' } });
    expect(() => typescriptRows(passFor([RULE]), () => ['src/a.ts'])).toThrow(
      'nitpicker-engine failed on the custom rules: boom',
    );
  });
});
