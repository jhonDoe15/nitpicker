import { Writable } from 'node:stream';
import { closeSync, openSync, readFileSync, writeSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../git/test-support/git-repository.mts';
import { runTasksInProcess } from './test-support/in-process-analyzers.mts';
import {
  cachedLine,
  createProgressReporter,
  formatDuration,
  reportingProgress,
  startLine,
} from './progress.mts';
import { type AnalyzerRequest, runAnalyzers, runScheduler } from './run-analyzers.mts';

const { temporaryRoot } = useGitFixtures();

function analyzer(
  name: string,
  {
    script = 'process.stdout.write(\'{"findings":[]}\')',
    dependencies,
  }: { readonly script?: string; readonly dependencies?: readonly string[] } = {},
) {
  return {
    name,
    version: '1',
    configurationHash: 'hash',
    exclusions: [],
    dependencies,
    createInvocation: () => ({
      command: process.execPath,
      args: ['-e', script],
      cwd: process.cwd(),
    }),
  };
}

function collectingStream(): { text: string; write: (line: string) => unknown } {
  const stream = { text: '', write: (line: string) => (stream.text += line) };
  return stream;
}

type RunOptions = {
  readonly analyzers: readonly unknown[];
  readonly runTasks: unknown;
  readonly snapshot?: string;
};

function options({ analyzers, runTasks, snapshot = 'head' }: RunOptions): AnalyzerRequest {
  const root = process.cwd();
  return {
    analyzers,
    projectRoot: root,
    policyRoot: root,
    toolRoot: root,
    liveProjectRoot: root,
    snapshot,
    baselineRoot: undefined,
    baselineMovesFile: undefined,
    headPolicyFile: undefined,
    mutationScope: undefined,
    logRoot: undefined,
    runTasks,
  };
}

describe('progress lines', () => {
  it('formats durations as seconds, then minutes and seconds', () => {
    expect([0, 400, 41_000, 59_600, 125_000].map(formatDuration)).toEqual([
      '<1s',
      '<1s',
      '41s',
      '1m00s',
      '2m05s',
    ]);
  });

  it('labels the phase, counts finished analyzers and leaves out quick successes', () => {
    const lines: string[] = [];
    const reportSettled = createProgressReporter({
      write: (line) => lines.push(line),
      label: 'head',
      total: 4,
    });

    reportSettled({ name: 'eslint-lint', status: 'done', elapsedMs: 41_000 });
    reportSettled({ name: 'prettier-format', status: 'done', elapsedMs: 9_000 });
    reportSettled({ name: 'coverage', status: 'failed', elapsedMs: 3_000 });
    reportSettled({
      name: 'mutation',
      status: 'skipped',
      elapsedMs: undefined,
      because: 'coverage',
    });

    expect(lines).toEqual([
      'nitpicker: head eslint-lint done (41s), 1 of 4\n',
      'nitpicker: head coverage failed (3s), 3 of 4\n',
      'nitpicker: head mutation skipped (coverage failed), 4 of 4\n',
    ]);
  });

  it('words the start and cached lines per phase', () => {
    expect(startLine({ label: 'head', total: 9 })).toBe('nitpicker: head: running 9 analyzers\n');
    expect(startLine({ label: 'base', total: 1 })).toBe('nitpicker: base: running 1 analyzer\n');
    expect(cachedLine({ label: 'base', count: 7, directory: '/project/cache' })).toBe(
      'nitpicker: base 7 analyzers cached (/project/cache; use --no-cache to rerun)\n',
    );
    expect(cachedLine({ label: 'base', count: 1, directory: undefined })).toBe(
      'nitpicker: base 1 analyzer cached (remote cache; use --no-cache to rerun)\n',
    );
  });

  it('prints a cache folder inside the current folder relative to it', () => {
    const directory = path.join(process.cwd(), '.git', 'nitpicker', 'cache');

    expect(cachedLine({ label: 'base', count: 2, directory })).toBe(
      `nitpicker: base 2 analyzers cached (${path.join('.git', 'nitpicker', 'cache')}; use --no-cache to rerun)\n`,
    );
  });
});

describe('progress during runAnalyzers', () => {
  it('prints a start line, then a line per failed or skipped analyzer', async () => {
    const stream = collectingStream();

    await runAnalyzers(
      options({
        analyzers: [
          analyzer('coverage', { script: 'process.exit(3)' }),
          analyzer('mutation', { dependencies: ['coverage'] }),
          analyzer('lint'),
        ],
        runTasks: reportingProgress(runTasksInProcess, stream),
      }),
    );

    const lines = stream.text.split('\n').filter(Boolean);
    expect(lines[0]).toBe('nitpicker: head: running 3 analyzers');
    expect(lines.slice(1)).toEqual([
      expect.stringMatching(/^nitpicker: head coverage failed \(<1s\), 1 of 3$/u),
      'nitpicker: head mutation skipped (coverage failed), 2 of 3',
    ]);
  });

  it('prints nothing when no analyzer runs', async () => {
    const stream = collectingStream();

    await runAnalyzers(
      options({
        analyzers: [],
        runTasks: reportingProgress(runTasksInProcess, stream),
      }),
    );

    expect(stream.text).toBe('');
  });

  it('streams lines from the real scheduler to the progress stream', async () => {
    const directory = temporaryRoot('nitpicker-progress-');
    const file = path.join(directory, 'stderr.txt');
    const descriptor = openSync(file, 'w');
    const stream = { fd: descriptor, write: (line: string) => writeSync(descriptor, line) };

    try {
      const run = await runAnalyzers(
        options({
          analyzers: [analyzer('lint', { script: 'process.exit(3)' }), analyzer('format')],
          snapshot: 'base',
          runTasks: reportingProgress(runScheduler, stream),
        }),
      );
      expect(run.toolErrors).toHaveLength(1);
    } finally {
      closeSync(descriptor);
    }

    const lines = readFileSync(file, 'utf8').split('\n').filter(Boolean);
    expect(lines[0]).toBe('nitpicker: base: running 2 analyzers');
    expect(lines.slice(1)).toEqual([
      expect.stringMatching(/^nitpicker: base lint failed \((?:\d+s|<1s)\), [12] of 2$/u),
    ]);
  });

  it('keeps the run going when the progress stream can no longer be written', async () => {
    const stream = {
      fd: 3,
      write: (line: string) => {
        if (line.includes(' of ')) {
          throw new Error('EPIPE');
        }
      },
    };

    const run = await runAnalyzers(
      options({
        analyzers: [analyzer('lint', { script: 'process.exit(3)' }), analyzer('format')],
        snapshot: 'base',
        runTasks: reportingProgress(runScheduler, stream),
      }),
    );

    expect(run.toolErrors.map(({ tool }) => tool)).toEqual(['lint']);
  });

  it('keeps the run going when a closed pipe fails the progress writes later', async () => {
    const stream = Object.assign(
      new Writable({
        write: (_chunk, _encoding, done) => {
          done(Object.assign(new Error('write EPIPE'), { code: 'EPIPE' }));
        },
      }),
      { fd: 2 },
    );

    const run = await runAnalyzers(
      options({
        analyzers: [analyzer('lint', { script: 'process.exit(3)' }), analyzer('format')],
        snapshot: 'base',
        runTasks: reportingProgress(runScheduler, stream),
      }),
    );

    expect(run.toolErrors.map(({ tool }) => tool)).toEqual(['lint']);
    expect(stream.destroyed).toBe(true);
  });
});
