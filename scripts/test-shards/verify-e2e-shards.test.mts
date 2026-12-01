import { AssertionError } from 'node:assert/strict';
import { describe, expect, it } from 'vitest';
import { assertShardPartition } from './verify-e2e-shards.mts';

const FIRST = 'a.e2e.test.mts';
const SECOND = 'b.e2e.test.mts';

describe('assertShardPartition', () => {
  const plan = { files: [FIRST, SECOND], shards: [[FIRST], [SECOND]], matrix: [1, 2] };

  it('asks for every shard of the matrix and accepts the planned files', async () => {
    const asked: unknown[] = [];

    await assertShardPartition(plan, (shard) => {
      asked.push(shard);
      return Promise.resolve([...(plan.shards[shard.index - 1] ?? [])]);
    });

    expect(asked).toEqual([
      { index: 1, count: 2 },
      { index: 2, count: 2 },
    ]);
  });

  it('accepts an empty shard that the matrix has beyond the plan', async () => {
    const asked: unknown[] = [];

    await assertShardPartition({ ...plan, matrix: [1, 2, 3] }, (shard) => {
      asked.push(shard.index);
      return Promise.resolve([...(plan.shards[shard.index - 1] ?? [])]);
    });

    expect(asked).toEqual([1, 2, 3]);
  });

  it('fails when a shard runs files the plan put elsewhere', async () => {
    const misplaced = new AssertionError({
      actual: [FIRST, SECOND],
      expected: [FIRST],
      operator: 'deepStrictEqual',
    });

    await expect(
      assertShardPartition(plan, () => Promise.resolve([FIRST, SECOND])),
    ).rejects.toThrow(misplaced);
  });
});
