import { describe, expect, it, onTestFinished } from 'vitest';
import { MEMORY_BROKER_VARIABLE, serveLedger } from '../memory/memory-broker.mts';
import { createWeightedSemaphore } from '../capacity.mts';
import { task } from '../test-support/analyzer-task.mts';
import { runScheduler } from './run-scheduler.mts';
import { scheduleTasks } from './schedule.mts';

describe('scheduleTasks', () => {
  it('runs its tasks under the memory broker of the run it belongs to', async () => {
    const ledger = await serveLedger({
      semaphore: createWeightedSemaphore(1024),
      capacity: 1024,
    });
    onTestFinished(async () => ledger.close());
    const script = `process.stdout.write('{"findings":[]}')`;
    const base = task('lint');

    const result = await scheduleTasks(
      [{ ...base, timeoutMs: 60_000, invocation: { ...base.invocation, args: ['-e', script] } }],
      {
        environment: {
          PATH: process.env['PATH'],
          [MEMORY_BROKER_VARIABLE]: ledger.environment[MEMORY_BROKER_VARIABLE],
        },
        signal: new AbortController().signal,
      },
    );

    expect(result.errors).toEqual([]);
    expect(result.reports.map(([name]) => name)).toEqual(['lint']);
  });
});

describe('runScheduler', () => {
  it('forwards XDG_CACHE_HOME from the run environment to scheduled tasks', async () => {
    const script = [
      'process.stdout.write(JSON.stringify({ findings: [{',
      "tool: 'lint', rule: 'env', path: 'a.ts', identity: 'env',",
      "message: process.env.XDG_CACHE_HOME ?? '', classification: 'enforceable'",
      '}] }))',
    ].join(' ');
    const base = task('lint');
    const scheduled = [
      { ...base, timeoutMs: 60_000, invocation: { ...base.invocation, args: ['-e', script] } },
    ];

    const withCache = await runScheduler(scheduled, undefined, {
      environment: { XDG_CACHE_HOME: '/custom/cache/home' },
    });
    const withoutCache = await runScheduler(scheduled, undefined, {});

    expect(withCache.errors).toEqual([]);
    expect(withoutCache.errors).toEqual([]);
    expect(withCache.reports[0]?.[1]).toEqual({
      findings: [
        {
          tool: 'lint',
          rule: 'env',
          path: 'a.ts',
          identity: 'env',
          message: '/custom/cache/home',
          classification: 'enforceable',
        },
      ],
    });
  });
});
