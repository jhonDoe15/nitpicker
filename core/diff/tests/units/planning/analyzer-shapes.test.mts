import { describe, expect, it } from 'vitest';
import { indexTasks } from '../../../execution/tasks.mts';
import { validateAnalyzer, validateInvocation } from '../../../execution/validation/analyzers.mts';
import { planAnalyzerShards, selectAnalyzerShard } from '../../../sharding/sharding.mts';

const task = {
  name: 'lint',
  dependencies: [],
  concurrencyWeight: 1,
  timeoutMs: 1,
  acceptedExitCodes: [0],
  invocation: { command: 'node', args: [] },
};

const analyzer = {
  name: 'lint',
  version: '1',
  configurationHash: 'h',
  exclusions: [],
  createInvocation: () => task.invocation,
};

describe('analyzer task validation', () => {
  it.each([
    [{ name: '' }, 'Analyzer task name must be a non-empty string'],
    [{ dependencies: [1] }, 'lint dependencies must be strings'],
    [{ concurrencyGroup: '' }, 'lint concurrencyGroup must be a non-empty string'],
    [
      { toleratedDependencyErrors: [''] },
      'lint toleratedDependencyErrors must be non-empty strings',
    ],
    [{ timeoutMs: 0 }, 'lint timeoutMs must be a positive integer'],
    [{ acceptedExitCodes: [-1] }, 'lint acceptedExitCodes must be non-negative integers'],
    [{ invocation: 'node' }, 'lint invocation is invalid'],
  ])('rejects %j', (change, message) => {
    expect(() => indexTasks([{ ...task, ...change }])).toThrow(new TypeError(message));
  });

  it('rejects a task list that is not an array and a repeated name', () => {
    expect(() => indexTasks({})).toThrow(new TypeError('Analyzer tasks must be an array'));
    expect(() => indexTasks([task, task])).toThrow(new Error('Duplicate analyzer task: lint'));
  });
});

describe('analyzer catalog validation', () => {
  it.each([
    [{ exclusions: 'a' }, 'lint exclusions must be an array of strings'],
    [{ createInvocation: 'run' }, 'lint must define createInvocation'],
    [{ dependencies: [''] }, 'lint dependencies must contain non-empty strings'],
    [{ concurrencyWeight: 0 }, 'lint concurrencyWeight must be a positive integer'],
    [{ concurrencyGroup: '' }, 'lint concurrencyGroup must be a non-empty string'],
    [{ findingExitCodes: [0] }, 'lint findingExitCodes must contain positive integers'],
    [{ reportedTools: [''] }, 'lint reportedTools must contain non-empty strings'],
    [{ timeoutMs: 1.5 }, 'lint timeoutMs must be a positive integer'],
  ])('rejects %j', (change, message) => {
    expect(() => {
      validateAnalyzer({ ...analyzer, ...change });
    }).toThrow(new TypeError(message));
  });

  it('rejects an invocation without a command', () => {
    expect(() => {
      validateInvocation('lint', { args: [] });
    }).toThrow(new TypeError('lint produced an invalid process invocation'));
  });
});

describe('analyzer shard validation', () => {
  const one = [{ name: 'a' }];

  it.each([
    [[], 1, 'Analyzer catalog must be a non-empty array'],
    [[{ name: '' }], 1, 'Analyzer name must be a non-empty string'],
    [[{ name: 'a' }, { name: 'a' }], 1, 'Duplicate analyzer: a'],
    [[{ name: 'a', dependencies: [''] }], 1, 'a dependencies must contain non-empty strings'],
    [one, 2, 'shardCount 2 exceeds 1 independent analyzer components'],
  ])('rejects the catalog %j', (analyzers, shardCount, message) => {
    expect(() => planAnalyzerShards(analyzers, shardCount)).toThrow(message);
  });

  it('rejects a shard index outside the plan', () => {
    expect(() => selectAnalyzerShard(one, 1, 1)).toThrow(
      new RangeError('shardIndex must be an integer between 0 and 0'),
    );
  });
});
