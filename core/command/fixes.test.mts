import { readFileSync, symlinkSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { runCli as nitpickerCli } from '../cli.mts';
import { exactText } from '../diff/reporting/test-support/output-expectations.mts';
import { policy } from '../diff/execution/test-support/analyzer-findings.mts';
import { captureOutput } from '../diff/reporting/test-support/output-capture.mts';
import { fixtureGit } from '../diff/git/test-support/git-repository.mts';
import { fakeAnalyzer, useCliFixtures } from './test-support/cli-harness.mts';
import { linkSentence } from './test-support/report-readers.mts';
import type { FixCommandCall } from './test-support/fixture-types.mts';
import { fieldAt } from '../../scripts/json/fields.mts';
import { parseJson, textOf } from '../../shared/values/readers.mts';
import { fileURLToPath } from 'node:url';
import { writeFiles } from '../diff/git/test-support/fixture-files.mts';
import { PROJECT_LAYER_VARIABLE as projectLayerVariable } from '../../languages/typescript/adapters/lint-engine/project-layer.mts';

const anyNumber: unknown = expect.any(Number);
const anyString: unknown = expect.any(String);
const sha40: unknown = expect.stringMatching(exactText`${/[a-f0-9]{40}/}`);
const sha64: unknown = expect.stringMatching(exactText`${/[a-f0-9]{64}/}`);
const PROJECT_LAYER_VARIABLE: string = projectLayerVariable;

const { createRepository, makeOutputRoot, makeTemporaryRoot, runCli } =
  useCliFixtures(nitpickerCli);

function isolatedCache() {
  return { NITPICKER_CACHE_DIR: makeTemporaryRoot('nitpicker-cli-cache-') };
}

describe('nitpicker CLI', () => {
  it('continues remaining fixers and comparison when a fixer fails', async () => {
    const repository = createRepository({
      'quality-policy.json': policy(),
      'src/main/changed.ts': 'export const changed = 1;\n',
      'src/main/format.mjs': 'export const format = 1;\n',
      'tests/placeholder.ts': 'export const placeholder = true;\n',
    });
    symlinkSync(
      path.join(fileURLToPath(new URL('../', import.meta.url)), '../node_modules'),
      path.join(repository.root, 'node_modules'),
      'dir',
    );
    writeFiles(repository.root, {
      'src/main/changed.ts': 'export let changed=3;\n',
      'src/main/format.mjs': 'export const format=2\n',
    });
    const output = captureOutput();
    const outputRoot = makeOutputRoot();
    const exitCode = await runCli({
      arguments_: ['--fix', '--base', repository.baseRef, '--output', outputRoot],
      currentProjectRoot: repository.root,
      environment: isolatedCache(),
      analyzers: [fakeAnalyzer()],
      executeFixCommand({ operation }: FixCommandCall) {
        if (operation === 'eslint-fix') {
          return { status: 2, stderr: '\u001B[31mfixture ESLint failure\u001B[39m' };
        }
        return undefined;
      },
      stdout: output.stdout,
      stderr: output.stderr,
    });

    expect(exitCode).toBe(2);
    expect(readFileSync(path.join(repository.root, 'src/main/format.mjs'), 'utf8')).toBe(
      'export const format = 2;\n',
    );
    expect(output.stdoutText).toEqual(`Fixed files:
src/main/changed.ts
src/main/format.mjs
Fix notes:
  prettier rewrote src/main/changed.ts, src/main/format.mjs
Base: ${repository.baseRef} (argument)

Quality gate summary
No new enforceable violations, but the run is incomplete:
✖ 1 tool error
  eslint-fix (fix): eslint-fix failed: fixture ESLint failure. ${linkSentence('fixersFail')}
Full diagnostics: ${outputRoot}/report.txt
`);
    expect(output.stderrText).toBe('');
    expect(parseJson(readFileSync(path.join(outputRoot, 'summary.json'), 'utf8'))).toEqual({
      requestedBaseRef: repository.baseRef,
      resolvedBaseSha: repository.baseSha,
      mergeBaseSha: repository.baseSha,
      headSha: sha40,
      policyHash: sha64,
      configOverrides: [],
      tools: [
        {
          name: 'fake-quality-analyzer',
          version: '1.0.0',
          configurationHash: 'fixture-policy',
          base: 0,
          head: 0,
          new: 0,
          resolved: 0,
          unchanged: 0,
          changedMetrics: 0,
          baseElapsedMs: anyNumber,
          headElapsedMs: anyNumber,
          elapsedMs: anyNumber,
        },
      ],
      exclusions: [],
      renamedPaths: 0,
      elapsedMs: anyNumber,
      generatedAt: anyString,
      workingTree: sha64,
      overallStatus: 'tool-error',
      newEnforceableFindings: 0,
      projectPath: '.',
      notices: [],
      mode: 'full',
    });
    expect(parseJson(readFileSync(path.join(outputRoot, 'tool-errors.json'), 'utf8'))).toEqual([
      {
        tool: 'eslint-fix',
        snapshot: 'fix',
        message: `eslint-fix failed: fixture ESLint failure. ${linkSentence('fixersFail')}`,
      },
    ]);
  });
  it('uses a renamed file base path for Prettier fix eligibility', async () => {
    const repository = createRepository({
      'quality-policy.json': policy(),
      'src/main/code.ts': 'export const code = true;\n',
      'src/main/legacy.json':
        '[\n{"legacy":true},\n{"legacy":true},\n{"legacy":true},\n{"legacy":true}\n]\n',
    });
    fixtureGit(repository.root, ['mv', 'src/main/legacy.json', 'src/main/legacy.yaml']);
    writeFiles(repository.root, {
      'src/main/legacy.yaml':
        '[\n{"legacy":true},\n{"legacy":true},\n{"legacy":true},\n{"legacy":true},\n{"legacy":false}\n]\n',
    });
    const output = captureOutput();
    let checkedBasePath: string | undefined;
    const exitCode = await runCli({
      arguments_: ['--fix', '--base', repository.baseRef, '--output', makeOutputRoot()],
      currentProjectRoot: repository.root,
      environment: isolatedCache(),
      analyzers: [fakeAnalyzer()],
      executeFixCommand({ operation, input }: FixCommandCall) {
        if (operation === 'prettier-base-check') {
          checkedBasePath = textOf(fieldAt(parseJson(input ?? ''), 'files', 0, 'filePath'));
        }
      },
      stdout: output.stdout,
      stderr: output.stderr,
    });

    expect(exitCode).toBe(0);
    expect(readFileSync(path.join(repository.root, 'src/main/legacy.yaml'), 'utf8')).toBe(
      '[\n{"legacy":true},\n{"legacy":true},\n{"legacy":true},\n{"legacy":true},\n{"legacy":false}\n]\n',
    );
    expect(checkedBasePath).toBe(path.join(repository.root, 'src/main/legacy.json'));
    expect(output.stdoutText).toEqual(
      expect.stringMatching(exactText`Fixed files:
(none)
Fix notes:
  prettier left src/main/legacy.yaml as is: already unformatted before your change
Base: ${repository.baseRef} (argument)

Quality gate summary
✓ No new enforceable violations
Full diagnostics: /tmp/nitpicker-cli-output-${/[A-Za-z0-9]{6}/}/reports/report.txt
`),
    );
    expect(output.stderrText).toBe('');
  });
  it('hands eslint --fix the ESLint project config the project opted into', async () => {
    const repository = createRepository({
      'quality-policy.json': policy(),
      'nitpicker.config.json': `${JSON.stringify({
        tools: { eslint: { precedence: ['nitpicker', 'project'] } },
      })}\n`,
      'eslint.config.mjs': "export default [{ rules: { 'object-shorthand': 'error' } }];\n",
      'src/main/changed.ts': 'export const changed = 1;\n',
      'tests/placeholder.ts': 'export const placeholder = true;\n',
    });
    writeFiles(repository.root, {
      'src/main/changed.ts': 'const changed = 1;\nexport const holder = { changed: changed };\n',
    });
    const layers: unknown[] = [];
    const output = captureOutput();
    const exitCode = await runCli({
      arguments_: ['--fix', '--base', repository.baseRef, '--output', makeOutputRoot()],
      currentProjectRoot: repository.root,
      environment: isolatedCache(),
      analyzers: [fakeAnalyzer()],
      executeFixCommand({ operation, environment }: FixCommandCall) {
        if (operation !== 'eslint-fix') {
          return undefined;
        }
        layers.push(parseJson(environment?.[PROJECT_LAYER_VARIABLE] ?? ''));
        return { status: 0, stdout: '[]', stderr: '' };
      },
      stdout: output.stdout,
      stderr: output.stderr,
    });

    expect(exitCode, output.stdoutText + output.stderrText).toBe(0);
    expect(layers).toEqual([
      {
        config: path.join(repository.root, 'eslint.config.mjs'),
        nitpickerFirst: true,
        addsRules: true,
      },
    ]);
  });
  it('rejects --fix --all without a rule', async () => {
    const output = captureOutput();
    expect(
      await runCli({
        arguments_: ['--fix', '--all'],
        stdout: output.stdout,
        stderr: output.stderr,
      }),
    ).toBe(2);
    expect(output.stderrText).toEqual(
      'nitpicker failed: --fix --all rewrites the whole project, so it needs the rule to fix: use nitpicker --fix --all --rule <tool/rule>\n',
    );
  });
  it('rejects --all combined with --base', async () => {
    const output = captureOutput();

    const exitCode = await runCli({
      arguments_: ['--all', '--base', 'x'],
      environment: isolatedCache(),
      stdout: output.stdout,
      stderr: output.stderr,
    });

    expect(exitCode).toBe(2);
    expect(output.stderrText.startsWith('nitpicker failed:')).toBe(true);
  });
  it('prints the single-command usage for --help', async () => {
    const output = captureOutput();

    const exitCode = await runCli({
      arguments_: ['--help'],
      stdout: output.stdout,
      stderr: output.stderr,
    });

    expect(exitCode).toBe(0);
    expect(output.stdoutText.startsWith('Usage: nitpicker')).toBe(true);
    expect(output.stderrText).toBe('');
  });
});
