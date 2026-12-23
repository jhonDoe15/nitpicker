import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { runCli as nitpickerCli } from '../cli.mts';
import { policy } from '../diff/execution/test-support/analyzer-findings.mts';
import { captureOutput } from '../diff/reporting/test-support/output-capture.mts';
import { fakeAnalyzer, useCliFixtures } from './test-support/cli-harness.mts';
import { resolveRunLockPath } from './run-lock.mts';

const { createRepository, makeOutputRoot, makeTemporaryRoot, runCli } =
  useCliFixtures(nitpickerCli);

describe('nitpicker progress and run lock', () => {
  function setup() {
    const repository = createRepository({
      'quality-policy.json': policy(),
      'src/main/clean.ts': 'export const clean = true;\n',
    });
    writeFileSync(path.join(repository.root, 'src/main/edited.ts'), 'export const edited = 1;\n');
    const cacheDirectory = makeTemporaryRoot('nitpicker-cli-cache-');
    const run = async (extra = {}) => {
      const output = captureOutput();
      const exitCode = await runCli({
        arguments_: ['--base', repository.baseRef, '--output', makeOutputRoot()],
        environment: { NITPICKER_CACHE_DIR: cacheDirectory },
        currentProjectRoot: repository.root,
        analyzers: [fakeAnalyzer()],
        stdout: output.stdout,
        stderr: output.stderr,
        progress: output.stderr,
        ...extra,
      });
      return { exitCode, output };
    };
    return { repository, run, cacheDirectory, lockPath: resolveRunLockPath(repository.root) };
  }
  it('prints a start line per phase to stderr and leaves out quick successful analyzers', async () => {
    const { run } = setup();

    const { exitCode, output } = await run();

    expect(exitCode).toBe(0);
    expect(output.stderrText.split('\n').filter(Boolean)).toEqual([
      'nitpicker: base: running 1 analyzer',
      'nitpicker: head: running 1 analyzer',
    ]);
    expect(output.stdoutText).not.toContain('nitpicker: head');
  });
  it('says the base was cached instead of running it again', async () => {
    const { run, cacheDirectory } = setup();
    await run();

    const { output } = await run();

    expect(output.stderrText.split('\n').filter(Boolean)).toEqual([
      `nitpicker: base 1 analyzer cached (${cacheDirectory}; use --no-cache to rerun)`,
      'nitpicker: head: running 1 analyzer',
    ]);
  });
  it('labels the single snapshot of --all as head', async () => {
    const { run } = setup();

    const { output } = await run({ arguments_: ['--all', '--output', makeOutputRoot()] });

    expect(output.stderrText.split('\n').filter(Boolean)).toEqual([
      'nitpicker: head: running 1 analyzer',
    ]);
  });
  it('says what to free when the disk is full', async () => {
    const { run } = setup();
    const full = Object.assign(new Error('ENOSPC: no space left on device, open'), {
      path: '/full/report.json',
    });
    const { exitCode, output } = await run({
      stdout: {
        write: () => {
          throw full;
        },
      },
    });

    expect(exitCode).toBe(2);
    expect(output.stderrText).toBe(
      'nitpicker: base: running 1 analyzer\nnitpicker: head: running 1 analyzer\n' +
        'nitpicker failed: ENOSPC: no space left on device, open\n' +
        'No space is left for /full/report.json. Free space on that disk, or point TMPDIR and ' +
        'NITPICKER_CACHE_DIR at a disk with room.\n',
    );
  });
  it('refuses to start while a live process holds the run lock', async () => {
    const { run, lockPath } = setup();
    writeFileSync(lockPath, `${String(process.ppid)}\n`);

    const { exitCode, output } = await run();

    expect(exitCode).toBe(2);
    expect(output.stderrText).toBe(
      `nitpicker: another run is in progress in this project (pid ${String(process.ppid)}); wait for it to finish.\n`,
    );
    expect(output.stdoutText).toBe('');
    expect(readFileSync(lockPath, 'utf8')).toBe(`${String(process.ppid)}\n`);
  });
  it('takes over a lock whose process is gone and removes it after the run', async () => {
    const { run, lockPath } = setup();
    writeFileSync(lockPath, '2147483646\n');

    const { exitCode } = await run();

    expect(exitCode).toBe(0);
    expect(existsSync(lockPath)).toBe(false);
  });
  it('removes the lock after a run that fails', async () => {
    const { run, lockPath } = setup();

    const { exitCode } = await run({ arguments_: ['--analyzer', 'unknown'] });

    expect(exitCode).toBe(2);
    expect(existsSync(lockPath)).toBe(false);
  });
});
