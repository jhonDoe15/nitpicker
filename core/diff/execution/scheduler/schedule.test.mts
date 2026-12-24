import { describe, expect, it, onTestFinished } from 'vitest';
import { MEMORY_BROKER_VARIABLE, serveLedger } from '../memory/memory-broker.mts';
import { createWeightedSemaphore } from '../capacity.mts';
import { task } from '../test-support/analyzer-task.mts';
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
