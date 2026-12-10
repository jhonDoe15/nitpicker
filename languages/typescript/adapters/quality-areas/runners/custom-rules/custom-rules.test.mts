import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { runCli as nitpickerCli } from '../../../../../../core/cli.mts';
import { captureOutput } from '../../../../../../core/diff/reporting/test-support/output-capture.mts';
import { writeFiles } from '../../../../../../core/diff/git/test-support/fixture-files.mts';
import { fixtureGit } from '../../../../../../core/diff/git/test-support/git-repository.mts';
import { useCliFixtures } from '../../../../../../core/command/test-support/cli-harness.mts';
import { nativeCompilerPath } from '../../../typed-engine/compiler-binary.mts';
import { findEngine } from '../../../../../../shared/engine/engine-binary.mts';
import { fieldOf, listOf, textOf } from '../../../../../../shared/values/readers.mts';
import { FILE_NOT_READ_RULE } from '../../../../../../shared/custom-rules/findings.mts';

const { createRepository, makeOutputRoot, runCli } = useCliFixtures(nitpickerCli);

const RULE = [
  'id: no-axios-without-timeout',
  'language: typescript',
  'message: "axios.create($$$ARGS) has no timeout, so a request can hang forever."',
  'labels: [reliability]',
  'match:',
  '  pattern: axios.create($$$ARGS)',
  '  not: { has: { kind: Property, has: { field: key, regex: ^timeout$ } } }',
  '',
].join('\n');

const DEBUGGER_RULE = [
  'id: no-debugger',
  'language: typescript',
  'message: "a debugger statement is left in"',
  'severity: warning',
  'match: { kind: DebuggerStatement }',
  '',
].join('\n');

const JAVA_RULE = [
  'id: sleep-in-loop',
  'language: java',
  'message: "sleeps in a loop"',
  'match: { pattern: Thread.sleep($MS), inside: { kind: WhileStatement } }',
  'examples:',
  '  invalid: ["while (true) { Thread.sleep(1); }"]',
  '',
].join('\n');

const PROMISE_RULE = [
  'id: promise-variable',
  'language: typescript',
  'message: "$NAME holds a promise"',
  'match:',
  '  kind: Identifier',
  '  pattern: $NAME',
  '  type: Promise',
  '  inside: { kind: VariableDeclarator, field: id, stopBy: neighbor }',
  'examples:',
  '  invalid: ["const /*^*/held = Promise.resolve(1);"]',
  '  valid: ["const held = 1;"]',
  '',
].join('\n');

const EXCEPTION = {
  rule: 'custom/no-axios-without-timeout',
  paths: ['src/legacy/**'],
  reason: 'kept as is',
};

const CONFIG = {
  preset: 'typescript',
  customRules: ['rules/debugger.yaml'],
  exceptions: [EXCEPTION],
};

const initialFiles = {
  'nitpicker.config.json': `${JSON.stringify(CONFIG)}\n`,
  '.nitpicker/rules/no-axios.yaml': RULE,
  'rules/debugger.yaml': DEBUGGER_RULE,
  'src/client.ts':
    "import axios from 'axios';\nexport const old = axios.create({ baseURL: '/' });\n",
};

const added = {
  'src/client.ts':
    `${initialFiles['src/client.ts']}export const fresh = axios.create({ baseURL: '/b' });\n` +
    'export const timed = axios.create({ timeout: 5 });\n',
  'src/legacy/old.ts': "import axios from 'axios';\nexport const lifted = axios.create({});\n",
  'src/debug.ts': 'export function stop(): void {\n  debugger;\n}\n',
};

function summaryOf(stdout: string): string[] {
  const lines = stdout.split('\n');
  const start = lines.indexOf('Quality gate summary');
  const end = lines.findIndex((line) => line.startsWith('Full diagnostics: '));
  return lines.slice(start, end).map((line) => line.split(' See https://', 1).join(''));
}

async function analyze(
  repository: ReturnType<typeof createRepository>,
  extra: readonly string[] = [],
) {
  const outputRoot = makeOutputRoot();
  const output = captureOutput();
  const exitCode = await runCli({
    arguments_: ['--base', repository.baseRef, '--output', outputRoot, ...extra],
    environment: process.env,
    currentProjectRoot: repository.root,
    analyzers: [],
    stdout: output.stdout,
    stderr: output.stderr,
  });
  const read = (file: string): unknown =>
    JSON.parse(readFileSync(path.join(outputRoot, file), 'utf8'));
  return {
    exitCode,
    output,
    summary: read('summary.json'),
    findings: listOf(read('new-findings.json')),
  };
}

describe.skipIf(findEngine(process.env) === undefined)('custom rule files in a run', () => {
  it('reports what the change adds, with the rule file labels, and lifts excepted paths', async () => {
    const repository = createRepository(initialFiles);
    writeFiles(repository.root, added);
    const { findings, output } = await analyze(repository);
    const rows = findings.map((finding) => ({
      tool: fieldOf(finding, 'tool'),
      rule: fieldOf(finding, 'rule'),
      path: fieldOf(finding, 'path'),
      classification: fieldOf(finding, 'classification'),
      labels: fieldOf(finding, 'labels'),
    }));
    expect(output.stderrText).not.toContain('custom-rules');
    expect(rows).toEqual([
      {
        tool: 'custom-rules',
        rule: 'custom/no-axios-without-timeout',
        path: 'src/client.ts',
        classification: 'enforceable',
        labels: ['reliability'],
      },
      {
        tool: 'custom-rules',
        rule: 'custom/no-debugger',
        path: 'src/debug.ts',
        classification: 'descriptive',
        labels: undefined,
      },
    ]);
    expect(textOf(fieldOf(findings[0], 'message'))).toBe(
      "axios.create({ baseURL: '/b' }) has no timeout, so a request can hang forever.",
    );
  });

  it('stops the run when a rule no longer matches its own example', async () => {
    const repository = createRepository(initialFiles);
    writeFiles(repository.root, {
      ...added,
      'rules/debugger.yaml': `${DEBUGGER_RULE}examples:\n  invalid: ["const kept = 1;"]\n`,
    });
    const { exitCode, output } = await analyze(repository);
    expect(exitCode).not.toBe(0);
    expect(summaryOf(output.stdoutText)).toEqual([
      'Quality gate summary',
      'No new enforceable violations, but the run is incomplete:',
      '✖ 2 tool errors (1 distinct)',
      '  custom-rules (base and head): custom-rules crashed with exit 2: Quality area adapter failed: ' +
        'the custom rule examples do not hold: ' +
        'rules/debugger.yaml: no-debugger: invalid example 1: gives no finding',
    ]);
  });

  it('stops a staged run whose rule files are not staged, naming them', async () => {
    const repository = createRepository(initialFiles);
    writeFiles(repository.root, {
      ...added,
      '.nitpicker/rules/extra.yaml': DEBUGGER_RULE.replace('no-debugger', 'no-debugger-two'),
      'more/extra.yaml': DEBUGGER_RULE.replace('no-debugger', 'no-debugger-three'),
      'nitpicker.config.json': `${JSON.stringify({ ...CONFIG, customRules: ['rules', 'more'] })}\n`,
    });
    fixtureGit(repository.root, ['add', 'nitpicker.config.json', 'src']);
    const { output } = await analyze(repository, ['--staged']);
    expect(output.stderrText).toBe(
      'nitpicker: --staged judges the index but reads the config from the working tree, and these files ' +
        'differ from the index: .nitpicker/rules/extra.yaml. Stage them, or run nitpicker without --staged.\n',
    );
    expect(summaryOf(output.stdoutText)).toEqual([
      'Quality gate summary',
      'No new enforceable violations, but the run is incomplete:',
      '✖ 2 tool errors (1 distinct)',
      '  custom-rules (base and head): custom-rules crashed with exit 2: Quality area adapter failed: ' +
        'these custom rule files are in the working tree but not in the snapshot being judged: ' +
        '.nitpicker/rules/extra.yaml, more/extra.yaml. nitpicker reads rule files from the judged snapshot ' +
        '(the index with --staged); stage or commit them, or m… (full text in the diagnostics file)',
    ]);
  });

  it('notes a file the rules could not read instead of passing it as clean', async () => {
    const repository = createRepository(initialFiles);
    writeFiles(repository.root, { ...added, 'src/broken.ts': 'export const = ;\n' });
    const { findings } = await analyze(repository);
    const notes = findings.filter((finding) => fieldOf(finding, 'rule') === FILE_NOT_READ_RULE);
    expect(notes.map((note) => [fieldOf(note, 'path'), fieldOf(note, 'classification')])).toEqual([
      ['src/broken.ts', 'descriptive'],
    ]);
  });

  it.skipIf(nativeCompilerPath() === undefined)(
    'runs rules that ask for types with the compiler',
    async () => {
      const repository = createRepository({
        'nitpicker.config.json': `${JSON.stringify({ preset: 'typescript' })}\n`,
        'tsconfig.json': `${JSON.stringify({
          compilerOptions: { strict: true, types: [], lib: ['ES2022'] },
          include: ['src'],
        })}\n`,
        '.nitpicker/rules/promise.yaml': PROMISE_RULE,
        'src/load.ts': 'export async function load(): Promise<number> {\n  return 1;\n}\n',
      });
      writeFiles(repository.root, {
        'src/use.ts':
          "import { load } from './load';\nexport const pending = load();\nexport const count = 1;\n",
      });
      const { findings, output } = await analyze(repository, [
        '--analyzer',
        'custom-rules',
        '--no-cache',
      ]);
      expect(output.stdoutText).not.toContain('tool error');
      expect(
        findings.map((finding) => [fieldOf(finding, 'rule'), fieldOf(finding, 'message')]),
      ).toEqual([['custom/promise-variable', 'pending holds a promise']]);
    },
  );

  it('leaves java rules on the Java preset to the Java analyzer, which has the build classpath', async () => {
    const repository = createRepository({
      'nitpicker.config.json': `${JSON.stringify({ preset: 'java' })}\n`,
      '.nitpicker/rules/sleep.yaml': JAVA_RULE,
      'settings.gradle': "rootProject.name = 'poller'\n",
      'src/main/java/app/Poller.java': 'package app;\n\nclass Poller {\n}\n',
    });
    writeFiles(repository.root, {
      'src/main/java/app/Poller.java': [
        'package app;',
        '',
        'class Poller {',
        '    void poll() throws InterruptedException {',
        '        while (true) {',
        '            Thread.sleep(10);',
        '        }',
        '    }',
        '}',
        '',
      ].join('\n'),
    });
    const { findings, output } = await analyze(repository, [
      '--analyzer',
      'custom-rules',
      '--no-cache',
    ]);
    expect(output.stdoutText).not.toContain('tool error');
    expect(findings).toEqual([]);
  });

  it('changes the policy hash when a rule file changes', async () => {
    const repository = createRepository(initialFiles);
    writeFiles(repository.root, added);
    const before = fieldOf((await analyze(repository)).summary, 'policyHash');
    writeFileSync(
      path.join(repository.root, 'rules/debugger.yaml'),
      DEBUGGER_RULE.replace('left in', 'still here'),
    );
    const after = fieldOf((await analyze(repository)).summary, 'policyHash');
    expect(typeof before).toBe('string');
    expect(after).not.toEqual(before);
  });
});
