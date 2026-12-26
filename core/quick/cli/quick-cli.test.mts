import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { runCli as nitpickerCli } from '../../cli.mts';
import {
  finding,
  findingLine,
  policy,
} from '../../diff/execution/test-support/analyzer-findings.mts';
import { fieldAt, listOf } from '../../../scripts/json/fields.mts';
import { parseJson } from '../../../shared/values/readers.mts';
import { captureOutput } from '../../diff/reporting/test-support/output-capture.mts';
import { writeFiles } from '../../diff/git/test-support/fixture-files.mts';
import { fakeAnalyzer, useCliFixtures } from '../../command/test-support/cli-harness.mts';

const { createRepository, makeOutputRoot, runCli } = useCliFixtures(nitpickerCli);

const ANALYZER_NAMES = ['structure', 'coverage', 'crap'];

function namedAnalyzer(name: string) {
  return { ...fakeAnalyzer(name), reportedTools: ['fake-quality-analyzer'] };
}

const QUICK_LINE =
  'Quick run: skipped coverage, crap. Run nitpicker without --quick before you finish.';

function repositoryWithFinding() {
  const repository = createRepository({
    'quality-policy.json': policy(),
    'src/main/clean.ts': 'export const clean = true;\n',
  });
  writeFiles(repository.root, {
    'src/main/added.ts': findingLine(finding({ identity: 'added-finding' })),
  });
  return repository;
}

async function run(
  repository: { readonly root: string; readonly baseRef: string },
  flags: readonly string[],
  outputRoot = makeOutputRoot(),
) {
  const output = captureOutput();
  const exitCode = await runCli({
    arguments_: ['--base', repository.baseRef, '--output', outputRoot, ...flags],
    environment: { NO_COLOR: '1' },
    currentProjectRoot: repository.root,
    analyzers: ANALYZER_NAMES.map(namedAnalyzer),
    stdout: output.stdout,
    stderr: output.stderr,
  });
  return { exitCode, output, outputRoot };
}

function consoleSummary(outputRoot: string, verdict: readonly string[]): string {
  return [
    'Base: comparison-base (argument)',
    '',
    'Quality gate summary',
    ...verdict,
    QUICK_LINE,
    `Full diagnostics: ${path.join(outputRoot, 'report.txt')}`,
    '',
  ].join('\n');
}

const ADDED_FINDING = [
  '✖ 1 new enforceable violation',
  '  src/main/added.ts',
  '    line 1: Fixture finding [fake-quality-analyzer/fixture-rule]',
];

function readSummary(outputRoot: string): unknown {
  return parseJson(readFileSync(path.join(outputRoot, 'summary.json'), 'utf8'));
}

function toolNamesOf(summary: unknown): unknown[] {
  return listOf(fieldAt(summary, 'tools')).map((tool) => fieldAt(tool, 'name'));
}

describe('nitpicker --quick', () => {
  it('runs only the fast analyzers and lists what it skipped in the console and summary.json', async () => {
    const { exitCode, output, outputRoot } = await run(repositoryWithFinding(), ['--quick']);

    expect(exitCode).toBe(1);
    expect(output.stdoutText).toBe(consoleSummary(outputRoot, ADDED_FINDING));
    const summary = readSummary(outputRoot);
    expect(toolNamesOf(summary)).toEqual(['structure']);
    expect(fieldAt(summary, 'mode')).toBe('quick');
    expect(fieldAt(summary, 'quick')).toEqual({
      skipped: ['coverage', 'crap'],
      message: QUICK_LINE,
    });
    expect(readFileSync(path.join(outputRoot, 'report.txt'), 'utf8')).toContain(QUICK_LINE);
  });

  it('keeps the meaning of the exit code for a clean quick run and still says it was quick', async () => {
    const repository = createRepository({
      'quality-policy.json': policy(),
      'src/main/clean.ts': 'export const clean = true;\n',
    });
    writeFiles(repository.root, { 'src/main/added.ts': 'export const added = true;\n' });

    const { exitCode, output, outputRoot } = await run(repository, ['--quick']);

    expect(exitCode).toBe(0);
    expect(output.stdoutText).toBe(consoleSummary(outputRoot, ['✓ No new enforceable violations']));
  });

  it('reports nothing to check without running anything when nothing changed', async () => {
    const repository = createRepository({
      'quality-policy.json': policy(),
      'src/main/clean.ts': 'export const clean = true;\n',
    });

    const { exitCode, output, outputRoot } = await run(repository, ['--quick']);

    expect(exitCode).toBe(0);
    expect(output.stdoutText).toBe(
      `No changes since comparison-base (${repository.baseSha.slice(0, 12)}); nothing to check.\n`,
    );
    expect(fieldAt(readSummary(outputRoot), 'mode')).toBe('quick');
  });

  it('does not mention quick mode or write a quick field on a full run', async () => {
    const { output, outputRoot } = await run(repositoryWithFinding(), []);

    expect(output.stdoutText).not.toContain('Quick run');
    expect(fieldAt(readSummary(outputRoot), 'quick')).toBeUndefined();
    expect(fieldAt(readSummary(outputRoot), 'mode')).toBe('full');
    expect(toolNamesOf(readSummary(outputRoot))).toEqual(['structure', 'coverage', 'crap']);
  });

  it('narrows to the analyzers that --analyzer names inside the quick set', async () => {
    const { exitCode, outputRoot } = await run(repositoryWithFinding(), [
      '--quick',
      '--analyzer',
      'structure',
    ]);

    expect(exitCode).toBe(1);
    expect(toolNamesOf(readSummary(outputRoot))).toEqual(['structure']);
  });

  it('refuses an --analyzer that quick mode skips', async () => {
    const { exitCode, output } = await run(repositoryWithFinding(), [
      '--quick',
      '--analyzer',
      'coverage',
    ]);

    expect(exitCode).toBe(2);
    expect(output.stderrText).toBe(
      'nitpicker failed: --analyzer coverage is skipped by --quick. Run it without --quick.\n',
    );
  });

  it('refuses sharding before it runs anything', async () => {
    const { exitCode, output } = await run(repositoryWithFinding(), [
      '--quick',
      '--shard-count',
      '2',
      '--shard-index',
      '0',
    ]);

    expect(exitCode).toBe(2);
    expect(output.stderrText).toBe(
      'nitpicker failed: --quick cannot be combined with --shard-count or --shard-index: a sharded run is the full gate split across jobs, and a quick run is fast enough for one process.\n',
    );
  });

  it('marks a --all snapshot as quick too', async () => {
    const repository = repositoryWithFinding();
    const outputRoot = makeOutputRoot();
    const output = captureOutput();

    const exitCode = await runCli({
      arguments_: ['--all', '--quick', '--output', outputRoot],
      environment: { NO_COLOR: '1' },
      currentProjectRoot: repository.root,
      analyzers: ANALYZER_NAMES.map(namedAnalyzer),
      stdout: output.stdout,
      stderr: output.stderr,
    });

    expect(exitCode).toBe(1);
    expect(output.stdoutText).toContain(QUICK_LINE);
    expect(fieldAt(readSummary(outputRoot), 'mode')).toBe('quick');
    expect(fieldAt(readSummary(outputRoot), 'quick', 'skipped')).toEqual(['coverage', 'crap']);
    expect(toolNamesOf(readSummary(outputRoot))).toEqual(['structure']);
  });
});
