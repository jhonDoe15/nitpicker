import { execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, afterEach, beforeAll, describe, expect, it } from 'vitest';
import {
  chainedSemaphore,
  createWeightedSemaphore,
} from '../../../../../../core/diff/execution/capacity.mts';
import {
  type MemoryBroker,
  serveLedger,
} from '../../../../../../core/diff/execution/memory/memory-broker.mts';
import { HEAD_POLICY_ENV } from '../../../../../../shared/head-policy.mts';
import { environmentWithoutGit } from '../../../../../../shared/test-support/environment/git-free-environment.mts';
import {
  leasedSessions,
  OWN_PROGRAM,
  SHARED_FILES,
  typescriptFiles,
  withTypedSessions,
} from './typed-sessions.mts';

const HERMETIC_GIT = {
  ...environmentWithoutGit(),
  GIT_CONFIG_GLOBAL: '/dev/null',
  GIT_CONFIG_NOSYSTEM: '1',
};
const GIT_TIMEOUT_MS = 10_000;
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

    expect(
      (
        await leasedSessions({
          fileCount,
          sourceMegabytes: 0,
          memory,
          atMost: 4,
          admitted: 0,
          sizes: OWN_PROGRAM,
        })
      ).count,
    ).toBe(count);
  });

  it('are as many as the free memory holds, which comes back when the engine ends', async () => {
    const memory = createWeightedSemaphore(2 * 1536);
    const first = await leasedSessions({
      fileCount: 90_000,
      sourceMegabytes: 0,
      memory,
      atMost: 4,
      admitted: 0,
      sizes: OWN_PROGRAM,
    });
    const beside = await leasedSessions({
      fileCount: 90_000,
      sourceMegabytes: 0,
      memory,
      atMost: 4,
      admitted: 0,
      sizes: OWN_PROGRAM,
    });
    first.release();
    const after = await leasedSessions({
      fileCount: 90_000,
      sourceMegabytes: 0,
      memory,
      atMost: 4,
      admitted: 0,
      sizes: OWN_PROGRAM,
    });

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
      const sessions = await leasedSessions({
        fileCount,
        sourceMegabytes: 0,
        memory: full,
        atMost: 4,
        admitted,
        sizes: OWN_PROGRAM,
      });

      expect(sessions.count).toBe(count);
    },
  );

  it.each([
    { admitted: 3_770, free: 0, count: 4 },
    { admitted: 3_200, free: 0, count: 2 },
    { admitted: 3_200, free: 800, count: 4 },
    { admitted: 0, free: 400, count: 2 },
  ])(
    'are $count that share their files on $admitted MB held and $free MB free',
    async ({ admitted, free, count }) => {
      const memory = createWeightedSemaphore(free);
      const asked = {
        fileCount: 9_000,
        sourceMegabytes: 39,
        memory,
        atMost: 4,
        admitted,
        sizes: SHARED_FILES,
      };

      expect((await leasedSessions(asked)).count).toBe(count);
    },
  );

  it.each([
    { free: 2_700, count: 1 },
    { free: 2_900, count: 1 },
    { free: 4_600, count: 4 },
  ])(
    'are $count when the first one needs more than is held and $free MB are free',
    async ({ free, count }) => {
      const memory = createWeightedSemaphore(free);
      const asked = { fileCount: 12_000, sourceMegabytes: 208, memory, atMost: 4, admitted: 4_600 };

      expect((await leasedSessions({ ...asked, sizes: SHARED_FILES })).count).toBe(count);
    },
  );

  it('add leased memory to what the step holds', async () => {
    const memory = createWeightedSemaphore(1536);
    const asked = {
      fileCount: 9_000,
      sourceMegabytes: 0,
      memory,
      atMost: 4,
      admitted: 6_800,
      sizes: OWN_PROGRAM,
    };

    expect((await leasedSessions(asked)).count).toBe(3);
  });

  it('are one without a memory ledger', async () => {
    const sessions = await leasedSessions({
      fileCount: 90_000,
      sourceMegabytes: 0,
      memory: undefined,
      atMost: 4,
      admitted: 0,
      sizes: OWN_PROGRAM,
    });

    expect(sessions.count).toBe(1);
  });
});

describe('the engine arguments for the typed rules', () => {
  it('ask for several compilers and give their memory back, also after a failure', async () => {
    const { environment } = await ledgerOf(1536);
    const lint = {
      environment: { ...environment, NITPICKER_MAX_PARALLEL: '2' },
      linted: () => ({ fileCount: 90_000, sourceMegabytes: 0 }),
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

    const lint = { environment, linted: () => ({ fileCount: 9_000, sourceMegabytes: 0 }) };

    expect(await withTypedSessions(lint, (given) => given)).toEqual(['--typed-sessions', '3']);
  });

  it('name nothing for one compiler', async () => {
    const lint = { environment: {}, linted: () => ({ fileCount: 90_000, sourceMegabytes: 0 }) };

    expect(await withTypedSessions(lint, (compilers) => compilers)).toEqual([]);
  });

  it('name the typed server that the run shares and take no memory for more compilers', async () => {
    const { environment } = await ledgerOf(100_000);
    const lint = {
      environment: { ...environment, NITPICKER_TYPED_SERVER: '/tmp/typed.sock' },
      linted: () => ({ fileCount: 90_000, sourceMegabytes: 0 }),
    };

    expect(await withTypedSessions(lint, (compilers) => compilers)).toEqual([
      '--server',
      '/tmp/typed.sock',
    ]);
  });
});

describe('the size of a project whose lint has not listed its files', () => {
  const folder = mkdtempSync(path.join(tmpdir(), 'typed-sessions-'));
  const root = path.join(folder, 'project');
  const policy = path.join(folder, 'policy.json');

  beforeAll(() => {
    mkdirSync(path.join(root, 'src/fixtures'), { recursive: true });
    execFileSync('git', ['init', '--quiet'], {
      cwd: root,
      env: HERMETIC_GIT,
      timeout: GIT_TIMEOUT_MS,
    });
    for (const file of ['src/a.ts', 'src/b.tsx', 'src/c.js', 'src/fixtures/d.mts']) {
      writeFileSync(path.join(root, file), ' '.repeat(512 * 1024));
    }
    writeFileSync(policy, JSON.stringify({ exclude: ['src/fixtures/**'] }));
  });

  afterAll(() => {
    rmSync(folder, { recursive: true, force: true });
  });

  it('leaves out what the policy excludes, which the memory estimate leaves out too', () => {
    expect(typescriptFiles(root, { [HEAD_POLICY_ENV]: policy })).toEqual({
      fileCount: 2,
      sourceMegabytes: 1,
    });
  });
});
