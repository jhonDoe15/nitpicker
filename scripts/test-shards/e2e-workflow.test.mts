import { describe, expect, it } from 'vitest';
import { classifyGates, shardMatrix, suiteFlag, workflowProblems } from './e2e-gates.mts';

describe('the problems of a suite workflow', () => {
  it('names everything a workflow without jobs lacks', () => {
    expect(workflowProblems(undefined, 'go')).toEqual([
      'go-shard must run test:go with --shard=${{ matrix.shard }}/${{ strategy.job-total }}',
      'go-shard-plan must run verify-e2e-shards.mts go',
      'one aggregate job must always run, need go-shard-plan and go-shard and check both results',
    ]);
  });

  it('wants the aggregate job to check the changes job when there is one', () => {
    const jobs = { changes: {}, total: { steps: [{ uses: 'x' }] } };

    expect(workflowProblems({ jobs }, 'go')).toEqual([
      'go-shard must run test:go with --shard=${{ matrix.shard }}/${{ strategy.job-total }}',
      'go-shard-plan must run verify-e2e-shards.mts go',
      'one aggregate job must always run, need go-shard-plan and go-shard and check both results',
      'the aggregate job must also need changes and check its result',
    ]);
  });
});

describe('the shards of a suite workflow', () => {
  it('are the numbers of the matrix of the shard job', () => {
    const jobs = { 'go-shard': { strategy: { matrix: { shard: [1, 'two', 3] } } } };

    expect(shardMatrix({ jobs }, 'go')).toEqual([1, 3]);
  });

  it.each([undefined, {}, { jobs: {} }, { jobs: { 'go-shard': {} } }])(
    'are none for %o',
    (workflow) => {
      expect(shardMatrix(workflow, 'go')).toEqual([]);
    },
  );
});

describe('the gates of listed cases', () => {
  it('expects no cases of a suite that listed nothing', () => {
    const candidates = [{ file: 'a.test.mts', flags: [suiteFlag('java')] }];

    const gates = classifyGates(candidates, { baseline: [], listed: {} });

    expect(gates.expected['java']).toEqual([]);
    expect(gates.problems).toEqual([
      'a.test.mts is gated by no suite flag',
      'a.test.mts reads NITPICKER_JAVA_E2E but does not list under it',
    ]);
  });

  it('expects a case under the one suite that gates its file', () => {
    const entry = { file: 'a.test.mts', name: 'runs' };
    const listings = { baseline: [], listed: { java: [entry], go: [{ ...entry, file: 'b' }] } };

    const gates = classifyGates([{ file: 'a.test.mts', flags: [] }], listings);

    expect(gates).toEqual({
      problems: [],
      expected: { java: ['a.test.mts > runs'], kotlin: [], python: [], go: [], rust: [] },
    });
  });
});
