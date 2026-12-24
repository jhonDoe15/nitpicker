import { describe, expect, it } from 'vitest';
import { analyzerRunOptions } from '../run-analyzers.mts';

describe('analyzerRunOptions', () => {
  it('writes no analyzer logs for a run without an output folder', () => {
    expect(analyzerRunOptions({ outputRoot: undefined, runTasks: undefined })).toEqual({
      runTasks: undefined,
      logRoot: undefined,
    });
  });
});
