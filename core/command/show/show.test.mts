import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { runCli as nitpickerCli } from '../../cli.mts';
import { runShowCommand } from './show.mts';
import {
  finding,
  findingLine,
  policy,
} from '../../diff/execution/test-support/analyzer-findings.mts';
import { captureOutput } from '../../diff/reporting/test-support/output-capture.mts';
import { maskedDiagnostics } from '../../diff/reporting/test-support/output-expectations.mts';
import { writeFiles } from '../../diff/git/test-support/fixture-files.mts';
import { fieldOf } from '../../../shared/values/readers.mts';
import { fakeAnalyzer, useCliFixtures } from '../test-support/cli-harness.mts';
import type { CliRunInput, FixtureRepository } from '../test-support/fixture-types.mts';

const { createRepository, makeOutputRoot, runCli } = useCliFixtures(nitpickerCli);
const FIRST = 'src/main/billing/first.ts';
const SECOND = 'src/main/orders/second.ts';
const LONG_MESSAGE = 'Fixture finding. A second sentence that only --details prints in full.';
const WARNING =
  'Warning: the working tree changed since this run, so these results may be out of date. Run nitpicker again.\n';
const COMPARISON_HEADER =
  'Showing the last comparison: base comparison-base, head <sha>, run at <time>\n';
const SNAPSHOT_HEADER = 'Showing the last --all run: head <sha>, run at <time>\n';
const DIAGNOSTICS = 'Full diagnostics: <report>\n';
const BILLING = `  src/main/billing/first.ts\n    line 1: ${LONG_MESSAGE} [fake-quality-analyzer/billing-rule]\n`;
const ORDERS =
  '  src/main/orders/second.ts\n    line 1: Fixture finding [fake-quality-analyzer/orders-rule]\n';
const TWO_VIOLATIONS = `Quality gate summary\n✖ 2 new enforceable violations\n${BILLING}${ORDERS}`;
const BY_ANALYZER = 'By analyzer:\n  fake-quality-analyzer: 2 enforceable, 0 descriptive\n';
const HELP_TEXT = [
  'Usage: nitpicker show [--all] [--rule <substring>]... [--path <file or folder>] [--details]' +
    ' [--output <dir>]',
  '',
  'Prints the summary of the last run again, without running any analyzer: the comparison in',
  'reports/quality/diff/, or the --all run in reports/quality/snapshot/ with --all (or when there',
  'is no comparison). --rule, --path and --details work as they do for a run. A warning says when',
  'the working tree changed since that run.',
  '',
  'Exit codes: 0 when the run passed; 1 when it had new enforceable findings, failing tests or a',
  'tool error; 2 when there is no report to show (run nitpicker first).',
  '',
].join('\n');

function failingRepository() {
  const repository = createRepository({
    'quality-policy.json': policy(),
    'src/main/clean.ts': 'export const clean = true;\n',
  });
  writeFiles(repository.root, {
    [FIRST]: findingLine(
      finding({ rule: 'billing-rule', identity: 'first', message: LONG_MESSAGE }),
    ),
    [SECOND]: findingLine(finding({ rule: 'orders-rule', identity: 'second' })),
  });
  return repository;
}

async function execute(
  repository: FixtureRepository,
  arguments_: readonly string[],
  extra: Partial<CliRunInput> = {},
) {
  const output = captureOutput();
  const exitCode = await runCli({
    arguments_,
    currentProjectRoot: repository.root,
    workingDirectory: repository.root,
    analyzers: [fakeAnalyzer()],
    snapshotAnalyzers: [fakeAnalyzer()],
    stdout: output.stdout,
    stderr: output.stderr,
    runTasks: undefined,
    ...extra,
  });
  return { exitCode, stdout: output.stdoutText, stderr: output.stderrText };
}

async function runThenShow(showArguments: readonly string[] = [], { all = false } = {}) {
  const repository = failingRepository();
  const outputRoot = makeOutputRoot();
  const run = await execute(repository, [
    ...(all ? ['--all'] : ['--base', repository.baseRef]),
    '--output',
    outputRoot,
  ]);
  const shown = await execute(repository, [
    'show',
    ...(all ? ['--all'] : []),
    '--output',
    outputRoot,
    ...showArguments,
  ]);
  return { repository, outputRoot, run, shown };
}

function normalized(stdout: string): string {
  return stdout
    .replace(/head [0-9a-f]{12}/u, 'head <sha>')
    .replace(/run at \S+/u, 'run at <time>')
    .replace(/\([0-9a-f]{12}\)/u, '(<sha>)')
    .replace(/Full diagnostics: .*\n/u, DIAGNOSTICS);
}

function summaryOf(stdout: string): string {
  return stdout.slice(stdout.indexOf('\nQuality'));
}

describe('nitpicker show after a failing comparison', () => {
  it('prints the console summary of the run again, names the run and exits 1', async () => {
    const { run, shown } = await runThenShow();

    expect(run.exitCode).toBe(1);
    expect(shown.exitCode).toBe(1);
    expect(shown.stderr).toBe('');
    expect(normalized(shown.stdout)).toBe(`${COMPARISON_HEADER}\n${TWO_VIOLATIONS}${DIAGNOSTICS}`);
    expect(summaryOf(shown.stdout)).toBe(summaryOf(run.stdout.replace(/^Base: .*\n/u, '')));
  });

  it('reads the default report folder without --output', async () => {
    const repository = failingRepository();
    await execute(repository, ['--base', repository.baseRef]);

    const shown = await execute(repository, ['show']);

    expect(shown.exitCode).toBe(1);
    expect(shown.stdout.split('\n').at(-2)).toBe(
      `Full diagnostics: ${path.join(repository.root, 'reports/quality/diff/report.txt')}`,
    );
    expect(normalized(shown.stdout)).toBe(`${COMPARISON_HEADER}\n${TWO_VIOLATIONS}${DIAGNOSTICS}`);
  });

  it('keeps the findings of a rule with --rule, and takes it more than once', async () => {
    const { shown } = await runThenShow(['--rule', 'billing']);
    const both = (await runThenShow(['--rule', 'billing', '--rule', 'orders-rule'])).shown;

    expect(normalized(shown.stdout)).toBe(
      `${COMPARISON_HEADER}Filtered by --rule billing.\n\n` +
        `Quality gate summary\n✖ 1 new enforceable violation\n${BILLING}${DIAGNOSTICS}`,
    );
    expect(normalized(both.stdout)).toBe(
      `${COMPARISON_HEADER}Filtered by --rule billing, orders-rule.\n\n${TWO_VIOLATIONS}${DIAGNOSTICS}`,
    );
    expect(shown.exitCode).toBe(1);
  });

  it('keeps the findings under a file or folder with --path, relative to the current folder', async () => {
    const folder = (await runThenShow(['--path', 'src/main/orders'])).shown;
    const file = (await runThenShow(['--path', FIRST])).shown;

    expect(normalized(folder.stdout)).toBe(
      `${COMPARISON_HEADER}Filtered by --path src/main/orders.\n\n` +
        `Quality gate summary\n✖ 1 new enforceable violation\n${ORDERS}${DIAGNOSTICS}`,
    );
    expect(normalized(file.stdout)).toBe(
      `${COMPARISON_HEADER}Filtered by --path ${FIRST}.\n\n` +
        `Quality gate summary\n✖ 1 new enforceable violation\n${BILLING}${DIAGNOSTICS}`,
    );
  });

  it('takes the path a summary prints from a folder inside the project too', async () => {
    const { repository, outputRoot } = await runThenShow();
    const output = captureOutput();

    runShowCommand({
      arguments_: ['--output', outputRoot, '--path', FIRST],
      currentProjectRoot: repository.root,
      workingDirectory: path.join(repository.root, 'src/main'),
      environment: {},
      stdout: output.stdout,
      stderr: output.stderr,
    });

    expect(normalized(output.stdoutText)).toBe(
      `${COMPARISON_HEADER}Filtered by --path ${FIRST}.\n\n` +
        `Quality gate summary\n✖ 1 new enforceable violation\n${BILLING}${DIAGNOSTICS}`,
    );
  });

  it('says so when nothing matches the filters, and still exits with the run result', async () => {
    const { shown } = await runThenShow(['--rule', 'no-such-rule']);

    expect(normalized(shown.stdout)).toBe(
      `${COMPARISON_HEADER}Filtered by --rule no-such-rule.\nNo findings match the filters.\n`,
    );
    expect(shown.exitCode).toBe(1);
  });

  it('prints every finding with its full message with --details', async () => {
    const detailed = (await runThenShow(['--details'])).shown;

    expect(normalized(detailed.stdout)).toBe(
      `${COMPARISON_HEADER}\nQuality gate summary\n✖ 2 new enforceable violations\n` +
        `  fake-quality-analyzer/billing-rule ${FIRST}:1\n    ${LONG_MESSAGE}\n` +
        `  fake-quality-analyzer/orders-rule ${SECOND}:1\n    Fixture finding\n${DIAGNOSTICS}`,
    );
  });

  it('rejects a path outside the project and an unknown option', async () => {
    const { repository, outputRoot } = await runThenShow();

    const outside = await execute(repository, [
      'show',
      '--output',
      outputRoot,
      '--path',
      '../elsewhere',
    ]);
    const unknown = await execute(repository, ['show', '--output', outputRoot, '--rules', 'x']);

    expect([outside.exitCode, unknown.exitCode]).toEqual([2, 2]);
    expect(outside.stderr).toBe(
      `nitpicker failed: --path ../elsewhere is outside the project ${repository.root}\n`,
    );
    expect(unknown.stderr).toBe(
      'nitpicker failed: Unknown argument: --rules. Did you mean --rule? ' +
        'Usage: nitpicker show [--all] [--rule <substring>]... [--path <file or folder>] ' +
        '[--details] [--output <dir>]\n',
    );
  });

  it('warns in one line when the working tree changed since the run', async () => {
    const { repository, outputRoot } = await runThenShow();
    writeFileSync(path.join(repository.root, 'src/main/clean.ts'), 'export const clean = false;\n');

    const shown = await execute(repository, ['show', '--output', outputRoot]);

    expect(normalized(shown.stdout)).toBe(
      `${COMPARISON_HEADER}${WARNING}\n${TWO_VIOLATIONS}${DIAGNOSTICS}`,
    );
    expect(shown.exitCode).toBe(1);
  });

  it('warns about a new untracked file too', async () => {
    const { repository, outputRoot } = await runThenShow();
    writeFiles(repository.root, { 'src/main/extra.ts': 'export const extra = 1;\n' });

    expect(normalized((await execute(repository, ['show', '--output', outputRoot])).stdout)).toBe(
      `${COMPARISON_HEADER}${WARNING}\n${TWO_VIOLATIONS}${DIAGNOSTICS}`,
    );
  });

  it('exits 0 for a run that found nothing to check', async () => {
    const repository = createRepository({ 'quality-policy.json': policy(), 'src/a.ts': '' });
    const outputRoot = makeOutputRoot();
    await execute(repository, ['--base', repository.baseRef, '--output', outputRoot]);

    const shown = await execute(repository, ['show', '--output', outputRoot]);

    expect(shown.exitCode).toBe(0);
    expect(normalized(shown.stdout)).toBe(
      `${COMPARISON_HEADER}No changes since comparison-base (<sha>); nothing to check.\n`,
    );
  });
});

describe('nitpicker show with filters and a failed run', () => {
  it('keeps the tool errors in the filtered view instead of saying nothing matches', async () => {
    const { repository, outputRoot } = await runThenShow();
    writeFileSync(
      path.join(outputRoot, 'tool-errors.json'),
      JSON.stringify([{ tool: 'coverage', snapshot: 'head', message: 'coverage crashed: ENOENT' }]),
    );

    const shown = await execute(repository, [
      'show',
      '--output',
      outputRoot,
      '--rule',
      'no-such-rule',
    ]);

    expect(normalized(shown.stdout)).toBe(
      `${COMPARISON_HEADER}Filtered by --rule no-such-rule.\n\n` +
        'Quality gate summary\nNo new enforceable violations, but the run is incomplete:\n' +
        '✖ 1 tool error\n  coverage (head): ENOENT\n' +
        'Help with tool errors: https://github.com/jhonDoe15/nitpicker/blob/main/docs/troubleshooting.md#exit-code-2-and-tool-errors\n' +
        DIAGNOSTICS,
    );
    expect(shown.exitCode).toBe(1);
  });
});

describe('nitpicker show when both kinds of report exist', () => {
  it('shows the newer one and names it', async () => {
    const repository = failingRepository();
    await execute(repository, ['--base', repository.baseRef]);
    await execute(repository, ['--all']);

    const afterSnapshot = await execute(repository, ['show']);
    await execute(repository, ['--base', repository.baseRef]);
    const afterDiff = await execute(repository, ['show']);

    expect(normalized(afterSnapshot.stdout).split('\n')[0]).toBe(SNAPSHOT_HEADER.trimEnd());
    expect(normalized(afterDiff.stdout).split('\n')[0]).toBe(COMPARISON_HEADER.trimEnd());
  });
});

describe('nitpicker show without a report', () => {
  it('exits 2 and says to run nitpicker first', async () => {
    const repository = createRepository({ 'quality-policy.json': policy() });
    const outputRoot = makeOutputRoot();

    const shown = await execute(repository, ['show', '--output', outputRoot]);

    expect(shown).toEqual({
      exitCode: 2,
      stdout: '',
      stderr: `nitpicker show: no report in ${outputRoot}. Run nitpicker first.\n`,
    });
  });

  it('exits 2 and names a report that was cut short', async () => {
    const repository = failingRepository();
    const outputRoot = makeOutputRoot();
    await execute(repository, ['--base', repository.baseRef, '--output', outputRoot]);
    writeFileSync(path.join(outputRoot, 'summary.json'), '{');

    const shown = await execute(repository, ['show', '--output', outputRoot]);

    expect(shown).toEqual({
      exitCode: 2,
      stdout: '',
      stderr: `nitpicker failed: Cannot read the report ${path.join(outputRoot, 'summary.json')}. Run nitpicker again to write it.\n  caused by: Expected property name or '}' in JSON at position 1 (line 1 column 2)\n`,
    });
  });

  it('prints its usage with --help', async () => {
    const repository = createRepository({ 'quality-policy.json': policy() });

    const help = await execute(repository, ['show', '--help']);

    expect(help).toEqual({ exitCode: 0, stdout: HELP_TEXT, stderr: '' });
  });
});

describe('nitpicker show after an --all run', () => {
  it('prints the snapshot summary, filters it and exits 1', async () => {
    const { run, shown, repository, outputRoot } = await runThenShow([], { all: true });
    const filtered = await execute(repository, [
      'show',
      '--all',
      '--output',
      outputRoot,
      '--path',
      'src/main/billing',
    ]);

    expect(run.exitCode).toBe(1);
    expect(normalized(shown.stdout)).toBe(
      `${SNAPSHOT_HEADER}\nQuality snapshot summary\n✖ 2 enforceable findings\n${BILLING}${ORDERS}` +
        `${BY_ANALYZER}${DIAGNOSTICS}`,
    );
    expect(maskedDiagnostics(summaryOf(shown.stdout))).toBe(
      maskedDiagnostics(summaryOf(run.stdout)),
    );
    expect(shown.exitCode).toBe(1);
    expect(normalized(filtered.stdout)).toBe(
      `${SNAPSHOT_HEADER}Filtered by --path src/main/billing.\n\n` +
        `Quality snapshot summary\n✖ 1 enforceable finding\n${BILLING}${BY_ANALYZER}${DIAGNOSTICS}`,
    );
  });

  it('is what show finds when there is no comparison report', async () => {
    const repository = failingRepository();
    await execute(repository, ['--all']);

    const shown = await execute(repository, ['show']);
    const summary: unknown = JSON.parse(
      readFileSync(path.join(repository.root, 'reports/quality/snapshot/summary.json'), 'utf8'),
    );

    expect(normalized(shown.stdout)).toBe(
      `${SNAPSHOT_HEADER}\nQuality snapshot summary\n✖ 2 enforceable findings\n${BILLING}${ORDERS}` +
        `${BY_ANALYZER}${DIAGNOSTICS}`,
    );
    expect(shown.exitCode).toBe(1);
    expect(fieldOf(summary, 'workingTree')).toMatch(/^[0-9a-f]{64}$/u);
  });
});

describe('nitpicker show of a report that records little about its run', () => {
  it('names only what the summary holds', () => {
    const outputRoot = makeOutputRoot();
    writeFiles(outputRoot, {
      'summary.json': JSON.stringify({ workingTree: 1 }),
      'findings.json': '[]',
    });
    const output = captureOutput();

    const exitCode = runShowCommand({
      arguments_: ['--all', '--output', outputRoot, '--rule', 'none'],
      currentProjectRoot: outputRoot,
      environment: {},
      stdout: output.stdout,
      stderr: output.stderr,
    });

    expect([exitCode, output.stdoutText]).toEqual([
      0,
      'Showing the last --all run\nFiltered by --rule none.\nNo findings match the filters.\n',
    ]);
  });
});

describe('nitpicker show of a report that is too long for one summary', () => {
  it('leaves findings out, and prints them all with --path or --rule', () => {
    const outputRoot = makeOutputRoot();
    const findings = Array.from({ length: 40 }, (_, index) =>
      finding({
        path: FIRST,
        identity: String(index),
        message: `${String(index)} ${'x'.repeat(400)}`,
      }),
    );
    writeFiles(outputRoot, {
      'summary.json': '{}',
      'findings.json': JSON.stringify(findings),
    });
    const printed = (filters: readonly string[]) => {
      const output = captureOutput();
      runShowCommand({
        arguments_: ['--all', '--output', outputRoot, ...filters],
        currentProjectRoot: outputRoot,
        environment: {},
        stdout: output.stdout,
        stderr: output.stderr,
      });
      return output.stdoutText.split('x'.repeat(400)).length - 1;
    };

    expect(printed([])).toBeLessThan(20);
    expect(printed(['--path', path.join(outputRoot, 'src')])).toBe(40);
    expect(printed(['--rule', 'fixture-rule'])).toBe(40);
  });
});

describe('the --path filter of show without a working folder', () => {
  it('takes a path that names the project itself', () => {
    const root = makeOutputRoot();
    writeFiles(root, { 'summary.json': '{}', 'findings.json': '[]' });
    const output = captureOutput();

    runShowCommand({
      arguments_: ['--all', '--output', root, '--path', root],
      currentProjectRoot: root,
      environment: {},
      stdout: output.stdout,
      stderr: output.stderr,
    });

    expect(output.stdoutText.split('\n').slice(0, 3)).toEqual([
      'Showing the last --all run',
      `Filtered by --path ${root}.`,
      'No findings match the filters.',
    ]);
  });
});
