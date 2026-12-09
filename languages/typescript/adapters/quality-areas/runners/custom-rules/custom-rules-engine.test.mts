import { chmodSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import type { QualityAreaOptions } from '../../typed/area-types.mts';
import { runCustomRules } from './custom-rules.mts';
import { javaRows, typescriptRows, type Pass } from './engine-passes.mts';
import { UNREAD_JAVA_RULE } from '../../../../../../shared/custom-rules/java-rows.mts';
import { listRules } from './rule-list.mts';

type Reply = { status?: number; stdout?: string; stderr?: string; out?: unknown };
type Behavior = { check?: Reply; test?: Reply; typescript?: Reply; java?: Reply };

const STUB = `#!${process.execPath}
const fs = require('node:fs');
const path = require('node:path');
const behavior = JSON.parse(fs.readFileSync(path.join(__dirname, 'behavior.json'), 'utf8'));
const args = process.argv.slice(2);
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

  it('runs the typescript and java passes and reports the rows of known rules', () => {
    policy({ sources: ['rules'], languages: ['typescript', 'java'] });
    engine({
      check: CHECKED,
      typescript: { out: [['src/a.ts', 'custom/no-eval', 1, 1, 'no eval', 1, 5]] },
      java: {
        out: {
          findings: [{ file: 'src/B.java', rule: 'custom/no-b', line: 1, column: 1, message: 'b' }],
          syntaxErrorFiles: [],
        },
      },
    });
    expect(
      runCustomRules(optionsFor()).map(({ path: file, rule, classification }) => [
        file,
        rule,
        classification,
      ]),
    ).toEqual([
      ['src/a.ts', 'custom/no-eval', 'enforceable'],
      ['src/B.java', 'custom/no-b', 'descriptive'],
    ]);
  });

  it('leaves the java rules to the Java analyzer when the policy hands them over', () => {
    policy({ sources: ['rules'], languages: ['typescript', 'java'], javaAnalyzer: true });
    engine({
      check: CHECKED,
      typescript: { out: [['src/a.ts', 'custom/no-eval', 1, 1, 'no eval', 1, 5]] },
      java: { status: 3 },
    });
    expect(runCustomRules(optionsFor()).map(({ rule }) => rule)).toEqual(['custom/no-eval']);
  });

  it('defaults to the typescript languages and skips a java pass without java rules', () => {
    policy({ sources: ['rules'] });
    engine({
      check: { stdout: `${JSON.stringify([TS_RULE])}\n` },
      typescript: { out: [] },
    });
    expect(runCustomRules(optionsFor())).toEqual([]);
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
    expect(listRules(request)).toEqual([{ ...TS_RULE, labels: [] }]);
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
  };

  it('skips both passes without rules', () => {
    expect([typescriptRows(passFor([]), () => ['src/a.ts']), javaRows(passFor([]))]).toEqual([
      [],
      [],
    ]);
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

  it('fails when the java pass fails or writes an unreadable report', () => {
    engine({ java: { status: 3, stderr: 'java boom' } });
    expect(() => javaRows(passFor([RULE]))).toThrow(
      'nitpicker-engine failed on the custom rules: java boom',
    );
    engine({ java: { out: '// {' } });
    expect(() => javaRows(passFor([RULE]))).toThrow(
      'nitpicker-engine failed on the custom rules: unreadable Java report: ',
    );
  });

  it('replaces the rows of files the java grammar cannot read by one unread row', () => {
    engine({
      java: {
        out: {
          findings: [
            { file: 'src/B.java', rule: 'custom/no-eval', line: 1, column: 1, message: 'dropped' },
            { file: 'src/C.java', rule: 'custom/no-eval', line: 2, column: 3, message: 'kept' },
          ],
          syntaxErrorFiles: ['src/B.java'],
        },
      },
    });
    expect(javaRows(passFor([RULE]))).toEqual([
      { file: 'src/C.java', rule: 'custom/no-eval', line: 2, column: 3, message: 'kept' },
      {
        file: 'src/B.java',
        rule: UNREAD_JAVA_RULE,
        line: 1,
        column: 1,
        message: 'the Java grammar cannot read the whole file',
      },
    ]);
  });

  it('skips the java pass for a project without java files', () => {
    expect(javaRows({ ...passFor([RULE]), projectRoot: live })).toEqual([]);
  });
});
