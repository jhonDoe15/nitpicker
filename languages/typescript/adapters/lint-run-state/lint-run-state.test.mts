import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import {
  ENGINE_FINDINGS_FILE,
  engineFindingsFile,
  replayEngineFindingsFrom,
} from '../../../../shared/engine/engine-findings-file.mts';
import { shareLintRunState } from './lint-run-state.mts';

describe('shareLintRunState', () => {
  afterEach(() => {
    replayEngineFindingsFrom(undefined);
  });

  it('resolves a relative findings path against the working directory', () => {
    shareLintRunState({ [ENGINE_FINDINGS_FILE]: 'findings.json' });

    expect(engineFindingsFile()).toBe(path.resolve('findings.json'));
  });

  it('ignores a missing findings variable', () => {
    replayEngineFindingsFrom('previous.json');

    shareLintRunState({});

    expect(engineFindingsFile()).toBe(undefined);
  });

  it('ignores an empty findings variable', () => {
    shareLintRunState({ [ENGINE_FINDINGS_FILE]: '' });

    expect(engineFindingsFile()).toBe(undefined);
  });
});
