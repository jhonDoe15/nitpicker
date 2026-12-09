import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { runCli as nitpickerCli } from '../../../../../../core/cli.mts';
import { captureOutput } from '../../../../../../core/diff/reporting/test-support/output-capture.mts';
import { writeFiles } from '../../../../../../core/diff/git/test-support/fixture-files.mts';
import { useCliFixtures } from '../../../../../../core/command/test-support/cli-harness.mts';
import { findEngine } from '../../../../../../shared/engine/engine-binary.mts';
import { fieldOf, listOf, textOf } from '../../../../../../shared/values/readers.mts';
import { FILE_NOT_READ_RULE } from './findings.mts';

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

function analyze(repository: ReturnType<typeof createRepository>, extra: readonly string[] = []) {
  const outputRoot = makeOutputRoot();
  const output = captureOutput();
  const exitCode = runCli({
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
  it('reports what the change adds, with the rule file labels, and lifts excepted paths', () => {
    const repository = createRepository(initialFiles);
    writeFiles(repository.root, added);
    const { findings, output } = analyze(repository);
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

  it('stops the run when a rule no longer matches its own example', () => {
    const repository = createRepository(initialFiles);
    writeFiles(repository.root, {
      ...added,
      'rules/debugger.yaml': `${DEBUGGER_RULE}examples:\n  invalid: ["const kept = 1;"]\n`,
    });
    const { exitCode, output } = analyze(repository);
    expect(exitCode).not.toBe(0);
    expect(output.stdoutText).toContain('the custom rule examples do not hold');
    expect(output.stdoutText).toContain(
      'rules/debugger.yaml: no-debugger: invalid example 1: gives no finding',
    );
  });

  it('stops a staged run whose rule files are not staged, naming them', () => {
    const repository = createRepository(initialFiles);
    writeFiles(repository.root, {
      ...added,
      '.nitpicker/rules/extra.yaml': DEBUGGER_RULE.replace('no-debugger', 'no-debugger-two'),
      'more/extra.yaml': DEBUGGER_RULE.replace('no-debugger', 'no-debugger-three'),
      'nitpicker.config.json': `${JSON.stringify({ ...CONFIG, customRules: ['rules', 'more'] })}\n`,
    });
    execFileSync('git', ['add', 'nitpicker.config.json', 'src'], { cwd: repository.root });
    const { output } = analyze(repository, ['--staged']);
    expect(output.stderrText).toContain('differ from the index: .nitpicker/rules/extra.yaml');
    expect(output.stdoutText).toContain(
      'these custom rule files are in the working tree but not in the snapshot being judged: ' +
        '.nitpicker/rules/extra.yaml, more/extra.yaml.',
    );
  });

  it('notes a file the rules could not read instead of passing it as clean', () => {
    const repository = createRepository(initialFiles);
    writeFiles(repository.root, { ...added, 'src/broken.ts': 'export const = ;\n' });
    const { findings } = analyze(repository);
    const notes = findings.filter((finding) => fieldOf(finding, 'rule') === FILE_NOT_READ_RULE);
    expect(notes.map((note) => [fieldOf(note, 'path'), fieldOf(note, 'classification')])).toEqual([
      ['src/broken.ts', 'descriptive'],
    ]);
  });

  it('runs java rules on the Java preset, from .nitpicker/rules/', () => {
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
    const { findings, output } = analyze(repository, ['--analyzer', 'custom-rules', '--no-cache']);
    expect(output.stdoutText).not.toContain('tool error');
    expect(findings.map((finding) => [fieldOf(finding, 'rule'), fieldOf(finding, 'path')])).toEqual(
      [['custom/sleep-in-loop', 'src/main/java/app/Poller.java']],
    );
  });

  it('changes the policy hash when a rule file changes', () => {
    const repository = createRepository(initialFiles);
    writeFiles(repository.root, added);
    const before = fieldOf(analyze(repository).summary, 'policyHash');
    writeFileSync(
      path.join(repository.root, 'rules/debugger.yaml'),
      DEBUGGER_RULE.replace('left in', 'still here'),
    );
    const after = fieldOf(analyze(repository).summary, 'policyHash');
    expect(typeof before).toBe('string');
    expect(after).not.toEqual(before);
  });
});
