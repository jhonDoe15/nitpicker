import { describe, expect, it } from 'vitest';
import { progressEvent } from './outcomes.mts';
import { runTaskGraph } from './task-graph.mts';

describe('progressEvent', () => {
  it('counts a report without a list of findings as done', () => {
    expect(progressEvent({ name: 'lint', report: {}, elapsedMs: 1 })).toEqual({
      name: 'lint',
      status: 'done',
      elapsedMs: 1,
    });
  });
});

describe('runTaskGraph', () => {
  it('refuses an executor that is not a function', async () => {
    await expect(runTaskGraph([], { execute: 'run' })).rejects.toThrow(
      new TypeError('execute must be a function'),
    );
  });
});
