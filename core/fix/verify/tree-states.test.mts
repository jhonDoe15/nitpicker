import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../diff/git/test-support/git-repository.mts';
import { createJournal } from '../dry-run/journal.mts';
import { restoreFiles } from './tree-states.mts';

const { temporaryRoot } = useGitFixtures();

describe('restoreFiles', () => {
  it('leaves alone a name it cannot place or never recorded', () => {
    const journal = createJournal(temporaryRoot('nitpicker-tree-states-'));

    expect(restoreFiles(journal, ['../outside.txt', 'unrecorded.txt'])).toEqual([]);
  });
});
