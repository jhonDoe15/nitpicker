import { mkdirSync, readFileSync, realpathSync, symlinkSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { runCli as nitpickerCli } from '../cli.mts';
import { finding, findingLine, policy } from '../diff/execution/test-support/analyzer-findings.mts';
import { captureOutput } from '../diff/reporting/test-support/output-capture.mts';
import { maskedDiagnostics } from '../diff/reporting/test-support/output-expectations.mts';
import {
  crashingAnalyzer,
  fakeAnalyzer,
  useCliFixtures,
} from '../command/test-support/cli-harness.mts';
import { writeFiles } from '../diff/git/test-support/fixture-files.mts';
import type {
  CliRunInput,
  FixtureInvocationContext,
  FixtureRepository,
} from '../command/test-support/fixture-types.mts';
import { fieldAt, listOf } from '../../scripts/json/fields.mts';
import { parseJson } from '../../shared/values/readers.mts';

const { createRepository, makeOutputRoot, makeTemporaryRoot, runCli } =
  useCliFixtures(nitpickerCli);

type ScopedRun = CliRunInput & { repository: FixtureRepository; arguments_: string[] };

function repositoryWithTwoFolders(extraFiles: Record<string, string> = {}) {
  const repository = createRepository({
    'quality-policy.json': policy(),
    'src/orders/clean.ts': 'export const clean = true;\n',
    ...extraFiles,
  });
  writeFiles(repository.root, {
    'src/orders/order.ts': findingLine(finding({ identity: 'order-finding' })),
    'src/billing/bill.ts': findingLine(finding({ identity: 'bill-finding' })),
  });
  return repository;
}

async function runScoped({
  repository,
  arguments_,
  workingDirectory = repository.root,
  environment = {},
  ...overrides
}: ScopedRun) {
  const output = captureOutput();
  const outputRoot = makeOutputRoot();
  const exitCode = await runCli({
    arguments_: [...arguments_, '--output', outputRoot],
    environment: { NO_COLOR: '1', ...environment },
    workingDirectory,
    analyzers: [fakeAnalyzer()],
    snapshotAnalyzers: [fakeAnalyzer()],
    stdout: output.stdout,
    stderr: output.stderr,
    ...overrides,
  });
  return { exitCode, output, outputRoot };
}

function readReport(outputRoot: string, name: string) {
  return readFileSync(path.join(outputRoot, name), 'utf8');
}

function readSummary(outputRoot: string): unknown {
  return parseJson(readReport(outputRoot, 'summary.json'));
}

function comparisonOutput(
  { repository, outputRoot }: { repository: FixtureRepository; outputRoot: string },
  lines: string[],
) {
  return [
    `Base: ${repository.baseRef} (argument)`,
    '',
    'Quality gate summary',
    ...lines,
    `Full diagnostics: ${path.join(outputRoot, 'report.txt')}`,
    '',
  ].join('\n');
}

const ORDER_VIOLATION = [
  '✖ 1 new enforceable violation',
  '  src/orders/order.ts',
  '    line 1: Fixture finding [fake-quality-analyzer/fixture-rule]',
];

describe('nitpicker with paths', () => {
  it('gates a comparison only on findings under a folder and counts the rest', async () => {
    const repository = repositoryWithTwoFolders();

    const { exitCode, output, outputRoot } = await runScoped({
      repository,
      arguments_: ['src/orders', '--base', repository.baseRef],
    });

    expect(exitCode).toBe(1);
    expect(output.stdoutText).toBe(
      comparisonOutput({ repository, outputRoot }, [
        'Scope: src/orders (1 finding outside it not shown)',
        ...ORDER_VIOLATION,
      ]),
    );
    const summary = readSummary(outputRoot);
    expect([fieldAt(summary, 'scope'), fieldAt(summary, 'newEnforceableFindings')]).toEqual([
      { paths: ['src/orders'], outside: 1 },
      1,
    ]);
    expect(
      listOf(fieldAt(summary, 'tools')).map((tool) => [
        fieldAt(tool, 'name'),
        fieldAt(tool, 'head'),
        fieldAt(tool, 'new'),
      ]),
    ).toEqual([['fake-quality-analyzer', 2, 1]]);
    expect(readReport(outputRoot, 'report.txt').split('\n').slice(4, 7)).toEqual([
      'Status: completed',
      'Scope: src/orders (1 finding outside it not shown)',
      'New enforceable findings: 1',
    ]);
    const sarif = parseJson(readReport(outputRoot, 'report.sarif'));
    expect(
      listOf(fieldAt(sarif, 'runs')).flatMap((run) =>
        listOf(fieldAt(run, 'results')).map((result) =>
          fieldAt(result, 'locations', 0, 'physicalLocation', 'artifactLocation', 'uri'),
        ),
      ),
    ).toEqual(['src/orders/order.ts']);
    expect(
      listOf(parseJson(readReport(outputRoot, 'new-findings.json'))).map((entry) =>
        fieldAt(entry, 'path'),
      ),
    ).toEqual(['src/orders/order.ts']);
    expect(output.stderrText).toBe('');
  });

  it('passes when every new finding is outside the paths', async () => {
    const repository = repositoryWithTwoFolders();

    const { exitCode, output, outputRoot } = await runScoped({
      repository,
      arguments_: ['src/orders/clean.ts', '--base', repository.baseRef],
    });

    expect(exitCode).toBe(0);
    expect(output.stdoutText).toBe(
      comparisonOutput({ repository, outputRoot }, [
        'Scope: src/orders/clean.ts (2 findings outside it not shown)',
        '✓ No new enforceable violations',
      ]),
    );
  });

  it('reads paths relative to the current folder', async () => {
    const repository = repositoryWithTwoFolders();

    const { exitCode, outputRoot } = await runScoped({
      repository,
      arguments_: ['order.ts', '--base', repository.baseRef],
      workingDirectory: path.join(repository.root, 'src/orders'),
    });

    expect(exitCode).toBe(1);
    expect(fieldAt(readSummary(outputRoot), 'scope')).toEqual({
      paths: ['src/orders/order.ts'],
      outside: 1,
    });
  });

  it('runs the whole project when a path is the project folder', async () => {
    const repository = repositoryWithTwoFolders();

    const { exitCode, outputRoot } = await runScoped({
      repository,
      arguments_: ['.', '--base', repository.baseRef],
    });

    expect(exitCode).toBe(1);
    const summary = readSummary(outputRoot);
    expect([fieldAt(summary, 'scope'), fieldAt(summary, 'newEnforceableFindings')]).toEqual([
      undefined,
      2,
    ]);
  });

  it('finds the project from the first path when run from the repository top', async () => {
    const repository = createRepository({
      'services/orders/package.json': '{"name":"orders","version":"1.0.0"}\n',
      'services/orders/quality-policy.json': policy(),
    });
    writeFiles(repository.root, {
      'services/orders/src/order.ts': findingLine(finding({ identity: 'order-finding' })),
      'services/orders/src/other.ts': findingLine(finding({ identity: 'other-finding' })),
    });

    const { exitCode, outputRoot } = await runScoped({
      repository,
      arguments_: ['services/orders/src/order.ts', '--base', repository.baseRef],
    });

    expect(exitCode).toBe(1);
    expect(fieldAt(readSummary(outputRoot), 'scope')).toEqual({
      paths: ['src/order.ts'],
      outside: 1,
    });
  });

  it('shows only the findings under a folder with --all', async () => {
    const repository = repositoryWithTwoFolders();

    const { exitCode, output, outputRoot } = await runScoped({
      repository,
      arguments_: ['--all', 'src/billing'],
    });

    expect(exitCode).toBe(1);
    expect(maskedDiagnostics(output.stdoutText)).toBe(
      [
        '',
        'Quality snapshot summary',
        'Scope: src/billing (1 finding outside it not shown)',
        '✖ 1 enforceable finding',
        '  src/billing/bill.ts',
        '    line 1: Fixture finding [fake-quality-analyzer/fixture-rule]',
        'By analyzer:',
        '  fake-quality-analyzer: 1 enforceable, 0 descriptive',
        'Full diagnostics: <path>',
        '',
      ].join('\n'),
    );
    expect(fieldAt(readSummary(outputRoot), 'scope')).toEqual({
      paths: ['src/billing'],
      outside: 1,
    });
  });

  it('passes --all when the folder has no findings', async () => {
    const repository = repositoryWithTwoFolders();

    const { exitCode } = await runScoped({
      repository,
      arguments_: ['--all', 'src/orders/clean.ts'],
    });

    expect(exitCode).toBe(0);
  });

  it.each([
    ['a path that does not exist', ['src/missing.ts'], () => 'src/missing.ts matches no file'],
    [
      'a folder with no checked file',
      ['empty'],
      () => 'empty matches no file that nitpicker checks (none tracked or untracked)',
    ],
    [
      'a path outside the repository',
      ['..'],
      (root: string) => `.. is outside the repository ${root}`,
    ],
    [
      'a link that leads outside the repository',
      ['outlink'],
      (root: string) =>
        `outlink leads to ${realpathSync(path.dirname(root))}, outside the files of ${root}`,
    ],
    [
      'the Git folder',
      ['.git'],
      (root: string) => `.git leads to ${root}/.git, outside the files of ${root}`,
    ],
    ['an empty path', [''], () => 'A path argument is empty; give a file or folder'],
    [
      'a mistyped option that matches no file',
      ['caches'],
      () => 'caches matches no file. Did you mean cache? Run nitpicker --help for the options.',
    ],
    [
      'a path outside the project of the first path',
      ['services/orders/src', 'src/orders'],
      (root: string) =>
        `src/orders is outside the project ${root}/services/orders; give paths in one project`,
    ],
    [
      'a path in another project',
      ['src/orders', 'services/orders/src'],
      (root: string) =>
        `services/orders/src is in the project ${root}/services/orders, not in ${root}; give paths in one project`,
    ],
  ])('refuses %s', async (_case, paths, message) => {
    const repository = repositoryWithTwoFolders({
      'services/orders/package.json': '{"name":"orders","version":"1.0.0"}\n',
      'services/orders/src/order.ts': 'export const order = 1;\n',
    });
    mkdirSync(path.join(repository.root, 'empty'));
    symlinkSync(path.dirname(repository.root), path.join(repository.root, 'outlink'));

    const { exitCode, output } = await runScoped({
      repository,
      arguments_: [...paths, '--base', repository.baseRef],
    });

    expect(exitCode).toBe(2);
    expect(output.stderrText).toBe(`nitpicker failed: ${message(realpathSync(repository.root))}\n`);
  });

  it('names the scope in the GitHub step summary', async () => {
    const repository = repositoryWithTwoFolders();
    const summaryPath = path.join(makeTemporaryRoot('nitpicker-step-summary-'), 'summary.md');
    writeFileSync(summaryPath, '');

    await runScoped({
      repository,
      arguments_: ['src/orders', '--base', repository.baseRef],
      environment: { GITHUB_STEP_SUMMARY: summaryPath },
    });
    await runScoped({
      repository,
      arguments_: ['--all', 'src/billing'],
      environment: { GITHUB_STEP_SUMMARY: summaryPath },
    });

    const lines = readFileSync(summaryPath, 'utf8').split('\n');
    expect(lines.filter((line) => line.startsWith('Scope: '))).toEqual([
      'Scope: src/orders (1 finding outside it not shown)',
      'Scope: src/billing (1 finding outside it not shown)',
    ]);
  });

  it('still fails on a tool error outside the paths', async () => {
    const repository = repositoryWithTwoFolders();

    const { exitCode, outputRoot } = await runScoped({
      repository,
      arguments_: ['src/orders/clean.ts', '--base', repository.baseRef],
      analyzers: [crashingAnalyzer()],
    });

    expect(exitCode).toBe(2);
    expect(fieldAt(readSummary(outputRoot), 'overallStatus')).toBe('tool-error');
  });

  it('fixes only the changed files under the paths', async () => {
    const repository = repositoryWithTwoFolders();
    const fixed: string[] = [];

    await runScoped({
      repository,
      arguments_: ['--fix', 'src/orders', '--base', repository.baseRef],
      executeFixCommand({ operation, args }: { operation: string; args: readonly string[] }) {
        if (operation === 'eslint-fix') {
          fixed.push(...args.slice(args.indexOf('--') + 1));
        }
        return { status: 0, stdout: '', stderr: '' };
      },
    });

    expect(fixed).toEqual(['./src/orders/order.ts']);
  });

  it('refuses paths when the current folder is not in a repository', async () => {
    const repository = repositoryWithTwoFolders();
    const outside = realpathSync(makeTemporaryRoot('nitpicker-no-repository-'));

    const { exitCode, output } = await runScoped({
      repository,
      arguments_: [path.join(repository.root, 'src/orders')],
      workingDirectory: outside,
    });

    expect(exitCode).toBe(2);
    expect(output.stderrText).toBe(
      `nitpicker failed: ${outside} is not in a Git repository; run nitpicker from inside the repository\n` +
        '  caused by: Command failed: git rev-parse --show-toplevel\n',
    );
  });

  it('refuses paths with --shard-count', async () => {
    const repository = repositoryWithTwoFolders();

    const { exitCode, output } = await runScoped({
      repository,
      arguments_: ['src/orders', '--shard-count', '2', '--shard-index', '0'],
    });

    expect(exitCode).toBe(2);
    expect(output.stderrText).toBe(
      'nitpicker failed: Paths cannot be combined with --shard-count; shards always cover the whole project\n',
    );
  });

  it('hands the paths to the head analyzers only, for mutation to narrow to', async () => {
    const repository = repositoryWithTwoFolders();
    const seen: unknown[] = [];
    const recording = {
      ...fakeAnalyzer(),
      createInvocation(context: FixtureInvocationContext & { mutationScope?: unknown }) {
        seen.push([context.snapshot, context.mutationScope]);
        return fakeAnalyzer().createInvocation(context);
      },
    };

    await runScoped({
      repository,
      arguments_: ['src/orders', '--base', repository.baseRef, '--no-cache'],
      analyzers: [recording],
    });
    await runScoped({
      repository,
      arguments_: ['--all', 'src/orders'],
      snapshotAnalyzers: [recording],
    });
    await runScoped({ repository, arguments_: ['--all', '.'], snapshotAnalyzers: [recording] });

    expect(seen).toEqual([
      ['base', undefined],
      ['head', ['src/orders']],
      ['head', ['src/orders']],
      ['head', undefined],
    ]);
  });
});
