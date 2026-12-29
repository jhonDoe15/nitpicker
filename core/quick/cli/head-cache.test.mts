import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { runCli as nitpickerCli } from '../../cli.mts';
import {
  finding,
  findingLine,
  policy,
} from '../../diff/execution/test-support/analyzer-findings.mts';
import { captureOutput } from '../../diff/reporting/test-support/output-capture.mts';
import { fieldOf, listOf, parseJson, textOf } from '../../../shared/values/readers.mts';
import { fixtureGit } from '../../diff/git/test-support/git-repository.mts';
import { writeFiles, type FileMap } from '../../diff/git/test-support/fixture-files.mts';
import {
  crashingAnalyzer,
  fakeAnalyzer,
  useCliFixtures,
} from '../../command/test-support/cli-harness.mts';

import type { Analyzer } from '../../../shared/values/analyzers.mts';

const { createRepository, makeOutputRoot, makeTemporaryRoot, runCli } =
  useCliFixtures(nitpickerCli);

function setup(
  analyzers: readonly Analyzer[] = [
    { ...fakeAnalyzer('structure'), reportedTools: ['fake-quality-analyzer'] },
  ],
) {
  const repository = createRepository({
    'quality-policy.json': policy(),
    'src/main/clean.ts': 'export const clean = true;\n',
  });
  writeFiles(repository.root, {
    'src/main/added.ts': findingLine(finding({ identity: 'added-finding' })),
  });
  const cacheDirectory = makeTemporaryRoot('nitpicker-quick-head-cache-');
  const writeHead = (files: FileMap) => {
    writeFiles(repository.root, files);
  };
  const stageHead = (files: FileMap) => {
    writeFiles(repository.root, files);
    fixtureGit(repository.root, ['add', '--', ...Object.keys(files)]);
  };
  async function run(flags: readonly string[]) {
    const output = captureOutput();
    const progress = captureOutput();
    const outputRoot = makeOutputRoot();
    const isAll = flags.includes('--all');
    const baseFlags = isAll ? [] : ['--base', repository.baseRef];
    const exitCode = await runCli({
      arguments_: [...baseFlags, '--output', outputRoot, ...flags],
      environment: { NITPICKER_CACHE_DIR: cacheDirectory, NO_COLOR: '1' },
      currentProjectRoot: repository.root,
      analyzers,
      stdout: output.stdout,
      stderr: output.stderr,
      progress: progress.stderr,
    });
    const findingsFile = isAll ? 'findings.json' : 'new-findings.json';
    const findings = listOf(parseJson(readFileSync(path.join(outputRoot, findingsFile), 'utf8')));
    return {
      exitCode,
      stderr: output.stderrText,
      progress: progress.stderrText
        .split('\n')
        .filter(Boolean)
        .map((line) => line.replace(` (${cacheDirectory}; use --no-cache to rerun)`, '')),
      findings: findings.map((entry) => textOf(fieldOf(entry, 'identity'))),
      writeHead,
      stageHead,
    };
  }
  return Object.assign(run, { root: repository.root, writeHead, stageHead });
}

describe('the head side of a quick run in the findings cache', () => {
  it('reuses the head findings of an unchanged tree and runs again once the tree changes', async () => {
    const run = setup();
    await run(['--quick']);

    const repeated = await run(['--quick']);
    repeated.writeHead({
      'src/main/other.ts': findingLine(finding({ identity: 'other-finding' })),
    });
    const changed = await run(['--quick']);

    expect(repeated.progress).toEqual([
      'nitpicker: base 1 analyzer cached',
      'nitpicker: head 1 analyzer cached',
    ]);
    expect([repeated.exitCode, repeated.findings]).toEqual([1, ['added-finding']]);
    expect(changed.progress).toEqual([
      'nitpicker: base 1 analyzer cached',
      'nitpicker: head: running 1 analyzer',
    ]);
    expect(changed.findings.toSorted((a, b) => a.localeCompare(b))).toEqual([
      'added-finding',
      'other-finding',
    ]);
  });

  it('never caches the head of a full run', async () => {
    const run = setup();
    await run(['--quick']);

    expect((await run([])).progress).toEqual([
      'nitpicker: base 1 analyzer cached',
      'nitpicker: head: running 1 analyzer',
    ]);
  });
});

describe('the head side of --all --quick in the findings cache', () => {
  it('reuses cached findings on an unchanged tree and runs again after an edit', async () => {
    const run = setup();
    const first = await run(['--all', '--quick']);
    const repeated = await run(['--all', '--quick']);
    run.writeHead({
      'src/main/other.ts': findingLine(finding({ identity: 'other-finding' })),
    });
    const changed = await run(['--all', '--quick']);

    expect(first.progress).toEqual(['nitpicker: head: running 1 analyzer']);
    expect(repeated.progress).toEqual(['nitpicker: head 1 analyzer cached']);
    expect(repeated.stderr).toBe('');
    expect([repeated.exitCode, repeated.findings]).toEqual([1, ['added-finding']]);
    expect(changed.progress).toEqual(['nitpicker: head: running 1 analyzer']);
    expect(changed.findings.toSorted((a, b) => a.localeCompare(b))).toEqual([
      'added-finding',
      'other-finding',
    ]);
  });

  it('never caches a full --all run and never reuses --all --quick entries for one', async () => {
    const run = setup();
    await run(['--all', '--quick']);

    const firstFull = await run(['--all']);
    const secondFull = await run(['--all']);

    expect(firstFull.progress).toEqual(['nitpicker: head: running 1 analyzer']);
    expect(secondFull.progress).toEqual(['nitpicker: head: running 1 analyzer']);
  });

  it('bypasses the head cache when --no-cache is passed', async () => {
    const run = setup();
    await run(['--all', '--quick']);

    const uncached = await run(['--all', '--quick', '--no-cache']);

    expect(uncached.progress).toEqual(['nitpicker: head: running 1 analyzer']);
  });

  it('keys --all --quick apart from a quick comparison run', async () => {
    const run = setup();
    await run(['--quick']);

    const snapshot = await run(['--all', '--quick']);

    expect(snapshot.progress).toEqual(['nitpicker: head: running 1 analyzer']);
  });

  it('invalidates --all --quick --staged when config changes even on the same staged tree', async () => {
    const run = setup();
    run.stageHead({
      'src/main/staged.ts': findingLine(finding({ identity: 'staged-finding' })),
    });
    await run(['--all', '--quick', '--staged']);
    run.writeHead({ 'src/main/unstaged.ts': 'export const unstaged = true;\n' });
    const cached = await run(['--all', '--quick', '--staged']);
    run.writeHead({
      'nitpicker.config.json': JSON.stringify({ base: 'origin/main' }),
    });
    const reconfigured = await run(['--all', '--quick', '--staged']);

    expect(cached.progress).toEqual(['nitpicker: head 1 analyzer cached']);
    expect(cached.findings).toEqual(['staged-finding']);
    expect(reconfigured.progress).toEqual(['nitpicker: head: running 1 analyzer']);
  });

  it('does not cache a failed analyzer or a tool-error finding in --all --quick', async () => {
    const crashing = setup([crashingAnalyzer()]);
    const first = await crashing(['--all', '--quick']);
    const second = await crashing(['--all', '--quick']);

    const toolErrorFinding = setup([
      { ...fakeAnalyzer('structure'), reportedTools: ['fake-quality-analyzer'] },
    ]);
    toolErrorFinding.writeHead({
      'src/main/added.ts': findingLine(
        finding({ identity: 'tool-err', classification: 'tool-error' }),
      ),
    });
    await toolErrorFinding(['--all', '--quick']);
    const repeatedError = await toolErrorFinding(['--all', '--quick']);

    expect([first.exitCode, second.exitCode]).toEqual([2, 2]);
    expect(second.progress[0]).toBe('nitpicker: head: running 1 analyzer');
    expect(repeatedError.exitCode).toBe(2);
    expect(repeatedError.progress[0]).toBe('nitpicker: head: running 1 analyzer');
  });

  it('invalidates change-history in --all --quick when HEAD changes with the same tree', async () => {
    const run = setup([
      { ...fakeAnalyzer('structure'), reportedTools: ['fake-quality-analyzer'] },
      { ...fakeAnalyzer('change-history'), reportedTools: ['fake-quality-analyzer'] },
    ]);
    fixtureGit(run.root, ['add', 'src/main/added.ts']);
    fixtureGit(run.root, ['commit', '-m', 'add file']);
    await run(['--all', '--quick']);

    fixtureGit(run.root, ['commit', '--allow-empty', '-m', 'same tree new commit']);
    const afterCommit = await run(['--all', '--quick']);

    expect(afterCommit.progress).toEqual([
      'nitpicker: head 1 analyzer cached',
      'nitpicker: head: running 1 analyzer',
    ]);
  });
});
