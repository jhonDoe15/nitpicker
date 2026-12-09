import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { runCli as nitpickerCli } from '../../../../../../core/cli.mts';
import { captureOutput } from '../../../../../../core/diff/reporting/test-support/output-capture.mts';
import { writeFiles } from '../../../../../../core/diff/git/test-support/fixture-files.mts';
import { useCliFixtures } from '../../../../../../core/command/test-support/cli-harness.mts';
import { findEngine } from '../../../../../../shared/engine/engine-binary.mts';
import { fieldOf, listOf, textOf } from '../../../../../../shared/values/readers.mts';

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

function analyze(repository: ReturnType<typeof createRepository>) {
  const outputRoot = makeOutputRoot();
  const output = captureOutput();
  const exitCode = runCli({
    arguments_: ['--base', repository.baseRef, '--output', outputRoot],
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
