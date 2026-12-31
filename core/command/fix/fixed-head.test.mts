import { describe, expect, it } from 'vitest';
import { headAfterFixes } from './fixed-head.mts';

const shared = {
  captureHead: () => 'shared',
  sharedHeadWorktree: {
    root: '/head',
    repositoryRoot: '/repository',
    commitSha: 'shared',
    lockPath: '/head.lock',
  },
};
const NOTHING = { fixedFiles: [], toolErrors: [] };

describe('the head of a project after its fixes', () => {
  it('stays the shared one when no fixer changed a file', () => {
    expect(headAfterFixes(shared, NOTHING)).toEqual(shared);
  });

  it('stays the shared one in a dry run, which puts the files back', () => {
    const shown = {
      fixedFiles: ['a.ts'],
      toolErrors: [],
      dryRun: { patch: Buffer.from(''), fixes: [] },
    };

    expect(headAfterFixes(shared, shown)).toEqual(shared);
  });

  it('is captured again when a fixer changed something or failed on the way', () => {
    const own = { captureHead: undefined, sharedHeadWorktree: undefined };

    expect(headAfterFixes(shared, { ...NOTHING, fixedFiles: ['a.ts'] })).toEqual(own);
    expect(headAfterFixes(shared, { ...NOTHING, fixedFindings: ['a.ts:1 renamed'] })).toEqual(own);
    expect(headAfterFixes(shared, { ...NOTHING, toolErrors: ['eslint-fix failed'] })).toEqual(own);
  });

  it('keeps the way a run without a shared head captures its own', () => {
    const { captureHead } = shared;

    expect(headAfterFixes({ captureHead }, { ...NOTHING, fixedFiles: ['a.ts'] })).toEqual({
      captureHead,
      sharedHeadWorktree: undefined,
    });
  });
});
