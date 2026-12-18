import { existsSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { parseArguments } from '../../../../../languages/typescript/adapters/eslint/arguments.mts';
import { runEslint } from '../../../../../languages/typescript/adapters/eslint-runner.mts';
import { fieldOf, textOf } from '../../../../../shared/values/readers.mts';
import type { ProfiledAnalyzer } from '../../../../../shared/values/analyzers.mts';
import { runQualityDiff } from '../../../comparison/run-diff.mts';
import {
  toolRoot,
  fakeEslintCliPath,
  comparisonOptions,
  fixtureAnalyzer,
  useEslintFixtures,
  policyFiles,
  sourceWithDebugger,
} from './test-support/eslint-fixtures.mts';
import { fieldAt } from '../../../../../scripts/json/fields.mts';
import { writeFiles } from '../../../git/test-support/fixture-files.mts';
import { commit } from '../../../git/test-support/git-repository.mts';
import { linkSentence } from '../../../../../shared/messages/test-support/link-sentence.mts';

const { createRepository, temporaryRoot } = useEslintFixtures();

const countAnchor: unknown = expect.stringMatching(/^count:/u);

const fixtureDependencyLockfile = `${JSON.stringify(
  {
    name: 'fixture',
    version: '1.0.0',
    lockfileVersion: 3,
    requires: true,
    packages: {
      '': {
        name: 'fixture',
        version: '1.0.0',
        dependencies: { 'fixture-dependency': 'file:vendor/fixture-dependency' },
      },
      'node_modules/fixture-dependency': { resolved: 'vendor/fixture-dependency', link: true },
      'vendor/fixture-dependency': { version: '1.0.0' },
    },
  },
  null,
  2,
)}\n`;

function dependencyAnalyzer(): ProfiledAnalyzer & Readonly<Record<string, unknown>> {
  return {
    name: 'dependency-analyzer',
    version: 'fixture',
    configurationHash: 'fixture',
    exclusions: [],
    requiresDependencies: true,
    createInvocation(context) {
      return {
        command: process.execPath,
        args: ['-e', 'process.stdout.write(JSON.stringify({ findings: [] }))'],
        cwd: textOf(fieldOf(context, 'toolRoot')),
      };
    },
  };
}

describe('ESLint snapshot isolation and failures', () => {
  it('uses prepared baseline dependencies without replacing them with head dependencies', async () => {
    const root = temporaryRoot('nitpicker-diff-');
    const projectRoot = path.join(root, 'base/project');
    const policyRoot = path.join(root, 'base/policy');
    writeFiles(projectRoot, {
      'package.json': '{"name":"fixture","version":"1.0.0"}\n',
      'node_modules/baseline-marker.txt': 'baseline dependencies\n',
      'src/main/source.ts': sourceWithDebugger('baseline'),
    });
    writeFiles(policyRoot, {
      ...policyFiles(),
      'package.json': '{"name":"fixture","version":"2.0.0"}\n',
    });

    const findings = await runEslint(
      parseArguments([
        '--analyzer-name',
        'eslint-lint',
        '--project-root',
        projectRoot,
        '--policy-root',
        policyRoot,
        '--tool-root',
        toolRoot,
        '--config',
        'eslint.config.mjs',
        '--pattern',
        'src/main/**/*.ts',
      ]),
    );

    expect(findings).toEqual([
      {
        tool: 'eslint-lint',
        rule: 'no-debugger',
        path: 'src/main/source.ts',
        identity:
          'message:`debugger` statement is not allowed|node:LastStatement|syntax:3e60f1dc2469d9ea675d7a1c|occurrence:1',
        message:
          '`debugger` statement is not allowed. If this is intended, add {"rule":"no-debugger","paths":["src/main/source.ts"],"reason":"..."} to "exceptions" in nitpicker.config.json.',
        location: { line: 2, column: 3 },
        classification: 'enforceable',
        symbol: 'baseline',
        anchor: { key: countAnchor },
        ratchet: {
          key: 'count:`debugger` statement is not allowed',
          value: 1,
          existingCodeOnly: true,
        },
      },
    ]);
    expect(existsSync(path.join(projectRoot, 'node_modules/baseline-marker.txt'))).toBe(true);
    expect(existsSync(path.join(policyRoot, 'node_modules'))).toBe(false);
  });
  it('uses dependencies prepared for a changed package manifest', async () => {
    const packageJson = {
      name: 'fixture',
      version: '1.0.0',
      dependencies: { 'fixture-dependency': 'file:vendor/fixture-dependency' },
      scripts: { check: 'old' },
    };
    const repository = createRepository({
      ...policyFiles(),
      'package.json': `${JSON.stringify(packageJson)}\n`,
      'package-lock.json': fixtureDependencyLockfile,
      'vendor/fixture-dependency/package.json': '{"name":"fixture-dependency","version":"1.0.0"}\n',
      'src/main/source.ts': 'export const source = true;\n',
    });
    writeFiles(repository.root, {
      'package.json': `${JSON.stringify({
        ...packageJson,
        scripts: { check: 'new' },
      })}\n`,
    });
    commit(repository.root, 'change package manifest');

    const report = await runQualityDiff(
      comparisonOptions(repository, [
        fixtureAnalyzer('eslint-lint', 'eslint.config.mjs', {
          eslintCliPath: fakeEslintCliPath,
        }),
        dependencyAnalyzer(),
      ]),
    );

    expect(fieldAt(report.summary, 'overallStatus')).toBe('completed');
    expect(report.toolErrors).toEqual([]);
  });
  it('gives ESLint the configured analyzer deadline, else its own 4 minutes', () => {
    const root = temporaryRoot('nitpicker-diff-');
    const projectRoot = path.join(root, 'base/project');
    writeFiles(projectRoot, { 'package.json': '{"name":"fixture"}\n' });
    const parse = (environment: Readonly<Record<string, string>>) =>
      parseArguments(
        [
          '--analyzer-name',
          'eslint-lint',
          '--project-root',
          projectRoot,
          '--policy-root',
          projectRoot,
          '--tool-root',
          toolRoot,
          '--config',
          'eslint.config.mjs',
          '--pattern',
          'src/main/**/*.ts',
        ],
        environment,
      ).timeoutMs;

    expect(parse({})).toBe(240_000);
    expect(parse({ NITPICKER_ANALYZER_TIMEOUT_MS: '1200000' })).toBe(1_200_000);
  });
  it('rejects direct filesystem roots outside generated worktrees', () => {
    const untrustedRoot = temporaryRoot('eslint-untrusted-root-');

    expect(() =>
      parseArguments([
        '--analyzer-name',
        'eslint-lint',
        '--project-root',
        untrustedRoot,
        '--policy-root',
        untrustedRoot,
        '--tool-root',
        toolRoot,
        '--config',
        'eslint.config.mjs',
        '--pattern',
        'src/main/**/*.ts',
      ]),
    ).toThrow(new Error('--project-root must be inside a generated quality-diff worktree'));
    expect(existsSync(path.join(untrustedRoot, 'node_modules'))).toBe(false);
  });
  it('rejects analyzer patterns that can leave the snapshot', async () => {
    const repository = createRepository({
      ...policyFiles(),
      'src/main/source.ts': 'export const source = true;\n',
    });
    writeFiles(repository.root, { 'head.txt': 'head\n' });
    commit(repository.root, 'create head');

    const report = await runQualityDiff(
      comparisonOptions(repository, [
        fixtureAnalyzer('eslint-lint', 'eslint.config.mjs', {
          patterns: ['../outside.ts'],
        }),
      ]),
    );

    expect(fieldAt(report.summary, 'overallStatus')).toBe('tool-error');
    expect(report.toolErrors).toHaveLength(2);
    expect(fieldAt(report.toolErrors, 0, 'message')).toEqual(
      `eslint-lint crashed with exit 2: ESLint differential adapter failed: --pattern must stay within the analyzed snapshot. ${String(linkSentence('typescriptToolFails'))}`,
    );
  });
  it.each(['malformed', 'configuration-error', 'crash', 'timeout'])(
    'reports ESLint %s as a tool error',
    async (mode) => {
      const repository = createRepository({
        ...policyFiles(),
        'src/main/source.ts': 'export const source = true;\n',
      });
      writeFiles(repository.root, { 'head.txt': 'head\n' });
      commit(repository.root, 'create head');

      const report = await runQualityDiff(
        comparisonOptions(repository, [
          fixtureAnalyzer('eslint-lint', 'eslint.config.mjs', {
            eslintCliPath: fakeEslintCliPath,
            eslintTimeoutMs: mode === 'timeout' ? 100 : undefined,
            environment: { NITPICKER_DIFF_FAKE_ESLINT_MODE: mode },
          }),
        ]),
      );

      expect(fieldAt(report.summary, 'overallStatus')).toBe('tool-error');
      expect(report.toolErrors).toHaveLength(2);
      expect(report.newFindings).toEqual([]);
    },
  );
});
