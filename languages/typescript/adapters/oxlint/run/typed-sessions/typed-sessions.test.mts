import { afterEach, describe, expect, it } from 'vitest';
import {
  chainedSemaphore,
  createWeightedSemaphore,
} from '../../../../../../core/diff/execution/capacity.mts';
import {
  type MemoryBroker,
  serveLedger,
} from '../../../../../../core/diff/execution/memory/memory-broker.mts';
import { leasedSessions, withTypedSessions } from './typed-sessions.mts';

const opened: MemoryBroker[] = [];

afterEach(async () => {
  for (const broker of opened.splice(0)) {
    await broker.close();
  }
});

async function ledgerOf(megabytes: number): Promise<MemoryBroker> {
  const semaphore = chainedSemaphore(createWeightedSemaphore(megabytes), undefined);
  const broker = await serveLedger({ semaphore, capacity: megabytes });
  opened.push(broker);
  return broker;
}

describe('the compilers the engine puts on the typed rules', () => {
  it.each([
    { fileCount: 999, count: 1 },
    { fileCount: 1000, count: 2 },
    { fileCount: 1500, count: 3 },
    { fileCount: 90_000, count: 4 },
  ])('are $count for $fileCount files when memory is free', async ({ fileCount, count }) => {
    const memory = createWeightedSemaphore(100_000);

    expect((await leasedSessions({ fileCount, memory, atMost: 4, admitted: 0 })).count).toBe(count);
  });

  it('are as many as the free memory holds, which comes back when the engine ends', async () => {
    const memory = createWeightedSemaphore(2 * 1536);
    const first = await leasedSessions({ fileCount: 90_000, memory, atMost: 4, admitted: 0 });
    const beside = await leasedSessions({ fileCount: 90_000, memory, atMost: 4, admitted: 0 });
    first.release();
    const after = await leasedSessions({ fileCount: 90_000, memory, atMost: 4, admitted: 0 });

    expect([first.count, beside.count, after.count]).toEqual([3, 1, 3]);
  });

  it.each([
    { admitted: 12_306, fileCount: 9_000, count: 4 },
    { admitted: 6_800, fileCount: 9_000, count: 2 },
    { admitted: 3_350, fileCount: 2_000, count: 1 },
    { admitted: 100_000, fileCount: 1_000, count: 2 },
  ])(
    'are $count on the $admitted MB that the step holds for $fileCount files',
    async ({ admitted, fileCount, count }) => {
      const full = createWeightedSemaphore(0);
      const sessions = await leasedSessions({ fileCount, memory: full, atMost: 4, admitted });

      expect(sessions.count).toBe(count);
    },
  );

  it('add leased memory to what the step holds', async () => {
    const memory = createWeightedSemaphore(1536);
    const asked = { fileCount: 9_000, memory, atMost: 4, admitted: 6_800 };

    expect((await leasedSessions(asked)).count).toBe(3);
  });

  it('are one without a memory ledger', async () => {
    const sessions = await leasedSessions({
      fileCount: 90_000,
      memory: undefined,
      atMost: 4,
      admitted: 0,
    });

    expect(sessions.count).toBe(1);
  });
});

describe('the engine arguments for the typed rules', () => {
  it('ask for several compilers and give their memory back, also after a failure', async () => {
    const { environment } = await ledgerOf(1536);
    const lint = {
      environment: { ...environment, NITPICKER_MAX_PARALLEL: '2' },
      fileCount: 90_000,
    };
    await expect(
      withTypedSessions(lint, () => {
        throw new Error('the engine failed');
      }),
    ).rejects.toThrow('the engine failed');

    expect(await withTypedSessions(lint, (compilers) => compilers)).toEqual([
      '--typed-sessions',
      '2',
    ]);
  });

  it('count the memory the scheduler admitted the step with', async () => {
    const environment = { NITPICKER_TASK_MEMORY_MB: '12306', NITPICKER_MAX_PARALLEL: '3' };

    expect(await withTypedSessions({ environment, fileCount: 9_000 }, (given) => given)).toEqual([
      '--typed-sessions',
      '3',
    ]);
  });

  it('name nothing for one compiler', async () => {
    const lint = { environment: {}, fileCount: 90_000 };

    expect(await withTypedSessions(lint, (compilers) => compilers)).toEqual([]);
  });

  it('name the typed server that the run shares and take no memory for more compilers', async () => {
    const { environment } = await ledgerOf(100_000);
    const lint = {
      environment: { ...environment, NITPICKER_TYPED_SERVER: '/tmp/typed.sock' },
      fileCount: 90_000,
    };

    expect(await withTypedSessions(lint, (compilers) => compilers)).toEqual([
      '--server',
      '/tmp/typed.sock',
    ]);
  });
});
