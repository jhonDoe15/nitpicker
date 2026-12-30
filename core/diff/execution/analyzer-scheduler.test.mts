import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { runTaskGraph } from './graph/task-graph.mts';
import { runScheduler } from './scheduler/run-scheduler.mts';
import { HEAD_POLICY_ENV } from '../../../shared/head-policy.mts';
import { fieldAt } from '../../../scripts/json/fields.mts';
import { resolveMaxParallel } from '../../../shared/processes/machine-capacity.mts';
import type { AnalyzerTask } from './tasks.mts';
import { flushScheduling, task } from './test-support/analyzer-task.mts';

afterEach(() => {
  vi.unstubAllEnvs();
  vi.restoreAllMocks();
});

const anyNumber: unknown = expect.any(Number);

function isRunning(pid: number): boolean {
  try {
    process.kill(pid, 0);
    return true;
  } catch {
    return false;
  }
}

function release(releases: ReadonlyMap<string, () => void>, name: string): void {
  releases.get(name)?.();
}

describe('analyzer scheduler', () => {
  it('takes every core and accepts an explicit slot count', () => {
    expect(resolveMaxParallel({}, 16)).toBe(16);
    expect(resolveMaxParallel({}, 2)).toBe(2);
    expect(resolveMaxParallel({ NITPICKER_MAX_PARALLEL: '6' }, 2)).toBe(6);
    expect(() => resolveMaxParallel({ NITPICKER_MAX_PARALLEL: '0' }, 4)).toThrow(
      /positive integer/,
    );
  });
  it('runs independent analyzers concurrently within the slot budget', async () => {
    const started: string[] = [];
    const releases = new Map<string, () => void>();
    const execution = runTaskGraph([task('a'), task('b'), task('c')], {
      maxParallel: 2,
      execute: ({ name }: AnalyzerTask) =>
        new Promise((resolve) => {
          started.push(name);
          releases.set(name, () => {
            resolve({ findings: [] });
          });
        }),
    });

    await flushScheduling();
    expect(started).toEqual(['a', 'b']);
    release(releases, 'a');
    await flushScheduling();
    expect(started).toEqual(['a', 'b', 'c']);
    release(releases, 'b');
    release(releases, 'c');

    await expect(execution).resolves.toEqual({
      reports: [
        ['a', { findings: [] }],
        ['b', { findings: [] }],
        ['c', { findings: [] }],
      ],
      errors: [],
      timings: [
        { name: 'a', elapsedMs: anyNumber },
        { name: 'b', elapsedMs: anyNumber },
        { name: 'c', elapsedMs: anyNumber },
      ],
    });
  });
  it('starts higher-priority analyzers first and preserves original result order', async () => {
    const started: string[] = [];
    const releases = new Map<string, () => void>();
    const tasks = [task('default'), task('high', { executionPriority: 1 }), task('equal')];
    const originalTasks = structuredClone(tasks);
    const execution = runTaskGraph(tasks, {
      maxParallel: 1,
      execute: ({ name }: AnalyzerTask) =>
        new Promise((resolve) => {
          started.push(name);
          releases.set(name, () => {
            resolve({ findings: [{ name }] });
          });
        }),
    });

    await flushScheduling();
    expect(started).toEqual(['high']);
    release(releases, 'high');
    await flushScheduling();
    expect(started).toEqual(['high', 'default']);
    release(releases, 'default');
    await flushScheduling();
    expect(started).toEqual(['high', 'default', 'equal']);
    release(releases, 'equal');

    await expect(execution).resolves.toEqual({
      reports: [
        ['default', { findings: [{ name: 'default' }] }],
        ['high', { findings: [{ name: 'high' }] }],
        ['equal', { findings: [{ name: 'equal' }] }],
      ],
      errors: [],
      timings: [
        { name: 'default', elapsedMs: anyNumber },
        { name: 'high', elapsedMs: anyNumber },
        { name: 'equal', elapsedMs: anyNumber },
      ],
    });
    expect(tasks).toEqual(originalTasks);
  });
  it('keeps equal and default priority analyzers in input order', async () => {
    const started: string[] = [];

    await runTaskGraph(
      [
        task('first', { executionPriority: 0 }),
        task('second'),
        task('third', { executionPriority: 0 }),
      ],
      {
        maxParallel: 1,
        execute: ({ name }: AnalyzerTask) => {
          started.push(name);
          return Promise.resolve({ findings: [] });
        },
      },
    );

    expect(started).toEqual(['first', 'second', 'third']);
  });
  it.each([-1, 1.5, Number.MAX_SAFE_INTEGER + 1, Number.POSITIVE_INFINITY, Number.NaN, null, '1'])(
    'rejects invalid execution priority %s before starting analyzers',
    async (executionPriority) => {
      const started: string[] = [];

      await expect(
        runTaskGraph([task('valid'), { ...task('invalid'), executionPriority }], {
          execute: ({ name }: AnalyzerTask) => {
            started.push(name);
            return Promise.resolve({ findings: [] });
          },
        }),
      ).rejects.toThrow(/executionPriority must be a non-negative safe integer/);
      expect(started).toEqual([]);
    },
  );
  it.each(['memoryMegabytes', 'ownProcessMegabytes'])(
    'rejects an invalid %s before starting analyzers',
    async (field) => {
      const started: string[] = [];

      await expect(
        runTaskGraph([task('valid'), { ...task('invalid'), [field]: -1 }], {
          execute: ({ name }: AnalyzerTask) => {
            started.push(name);
            return Promise.resolve({ findings: [] });
          },
        }),
      ).rejects.toThrow(`invalid ${field} must be a non-negative safe integer`);
      expect(started).toEqual([]);
    },
  );
  it.each([{ key: 'k' }, { file: 'f' }, { key: '', file: 'f' }, 'k'])(
    'rejects a checkpoint %j that names no key and file before starting analyzers',
    async (checkpoint) => {
      const started: string[] = [];

      await expect(
        runTaskGraph([task('valid'), { ...task('invalid'), checkpoint }], {
          execute: ({ name }: AnalyzerTask) => {
            started.push(name);
            return Promise.resolve({ findings: [] });
          },
        }),
      ).rejects.toThrow('invalid checkpoint must name a key and a file');
      expect(started).toEqual([]);
    },
  );
  it('reserves weighted capacity for expensive analyzers', async () => {
    const started: string[] = [];
    let releaseCoverage: (() => void) | undefined;
    const execution = runTaskGraph([task('coverage', { concurrencyWeight: 2 }), task('lint')], {
      maxParallel: 2,
      execute: ({ name }: AnalyzerTask) => {
        started.push(name);
        if (name === 'coverage') {
          return new Promise((resolve) => {
            releaseCoverage = () => {
              resolve({ findings: [] });
            };
          });
        }
        return Promise.resolve({ findings: [] });
      },
    });

    await flushScheduling();
    expect(started).toEqual(['coverage']);
    releaseCoverage?.();
    await expect(execution).resolves.toEqual({
      reports: [
        ['coverage', { findings: [] }],
        ['lint', { findings: [] }],
      ],
      errors: [],
      timings: [
        { name: 'coverage', elapsedMs: anyNumber },
        { name: 'lint', elapsedMs: anyNumber },
      ],
    });
    expect(started).toEqual(['coverage', 'lint']);
  });
  it('serializes analyzers that share an exclusive group', async () => {
    const started: string[] = [];
    const releases = new Map<string, () => void>();
    const execution = runTaskGraph(
      [
        task('eslint-a', { concurrencyGroup: 'eslint' }),
        task('eslint-b', { concurrencyGroup: 'eslint', executionPriority: 1 }),
      ],
      {
        maxParallel: 2,
        execute: ({ name }: AnalyzerTask) =>
          new Promise((resolve) => {
            started.push(name);
            releases.set(name, () => {
              resolve({ findings: [] });
            });
          }),
      },
    );

    await flushScheduling();
    expect(started).toEqual(['eslint-b']);
    release(releases, 'eslint-b');
    await flushScheduling();
    expect(started).toEqual(['eslint-b', 'eslint-a']);
    release(releases, 'eslint-a');
    await expect(execution).resolves.toEqual({
      reports: [
        ['eslint-a', { findings: [] }],
        ['eslint-b', { findings: [] }],
      ],
      errors: [],
      timings: [
        { name: 'eslint-a', elapsedMs: anyNumber },
        { name: 'eslint-b', elapsedMs: anyNumber },
      ],
    });
  });

  it('gives each run its own head policy and leaves the process environment alone', async () => {
    vi.stubEnv(HEAD_POLICY_ENV, undefined);
    const probe = {
      ...task('policy'),
      timeoutMs: 20_000,
      invocation: {
        command: process.execPath,
        args: [
          '-e',
          `process.stdout.write(JSON.stringify({ findings: [{ tool: 'policy', rule: 'probe', path: 'a.ts', identity: process.env.${HEAD_POLICY_ENV} ?? 'unset', message: 'policy', classification: 'enforceable' }] }))`,
        ],
        cwd: process.cwd(),
      },
    };

    const first = await runScheduler([probe], '/first/policy.json');
    const second = await runScheduler([probe], '/second/policy.json');

    expect(fieldAt(first, 'reports', 0, 1, 'findings', 0, 'identity')).toBe('/first/policy.json');
    expect(fieldAt(second, 'reports', 0, 1, 'findings', 0, 'identity')).toBe('/second/policy.json');
    expect(process.env[HEAD_POLICY_ENV]).toBeUndefined();
  });

  it('keeps the host of one run alive and idle for the next run in the same process', async () => {
    const root = mkdtempSync(path.join(tmpdir(), 'scheduler-hosts-'));
    const runner = path.join(root, 'runner.mjs');
    writeFileSync(
      runner,
      'export async function hostedRun(args, output) { output.stdout.write(JSON.stringify({ findings: [' +
        "{ tool: 'probe', rule: 'r', path: 'a', identity: 'i', message: String(process.pid), " +
        "classification: 'enforceable' }] })); return 0; }",
    );
    const probe = {
      ...task('probe'),
      timeoutMs: 20_000,
      invocation: {
        command: process.execPath,
        args: [runner],
        cwd: root,
        launch: 'hosted' as const,
      },
    };
    try {
      const first = await runScheduler([probe], undefined);
      const host = Number(fieldAt(first, 'reports', 0, 1, 'findings', 0, 'message'));
      const aliveBetweenRuns = isRunning(host);
      const second = await runScheduler([probe], undefined);

      expect([host === process.pid, aliveBetweenRuns]).toEqual([false, true]);
      expect(fieldAt(second, 'reports', 0, 1, 'findings', 0, 'message')).toBe(String(host));
    } finally {
      rmSync(root, { recursive: true, force: true });
    }
  });
});
