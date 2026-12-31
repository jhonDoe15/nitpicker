import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../diff/git/test-support/git-repository.mts';
import { createJournal, journalWriter } from '../dry-run/journal.mts';
import { restoreJournal } from '../dry-run/restore.mts';
import { createSnapshot } from '../engine/edits/snapshot.mts';
import { restoreFiles } from './tree-states.mts';

const { temporaryRoot } = useGitFixtures();

const NAME = 'a.txt';

function journaled() {
  const root = temporaryRoot('nitpicker-tree-states-');
  const file = path.join(root, NAME);
  writeFileSync(file, 'before\n');
  const journal = createJournal(root);
  const writer = journalWriter(journal);
  function write(text: string, snapshot = createSnapshot(root, [NAME])) {
    return writer.apply(snapshot, [
      {
        recipe: 'rename',
        safety: 'safe',
        fix: {
          finding: { tool: 'pmd', rule: 'Rule', path: NAME, line: 1 },
          edits: [{ type: 'write', path: NAME, text }],
        },
      },
    ]);
  }
  return { root, file, journal, write };
}

describe('restoreFiles', () => {
  it('leaves alone a name it cannot place or never recorded', () => {
    const journal = createJournal(temporaryRoot('nitpicker-tree-states-'));

    expect(restoreFiles(journal, ['../outside.txt', 'unrecorded.txt'])).toEqual([]);
  });

  it('can still put back a file that is written again after it was rolled back', () => {
    const { file, journal, write } = journaled();
    write('first\n');
    restoreFiles(journal, [NAME]);

    write('second\n');

    expect(restoreJournal(journal)).toEqual([]);
    expect(readFileSync(file, 'utf8')).toBe('before\n');
  });

  it('keeps an edit made between a refused write and a later one', () => {
    const { root, file, journal, write } = journaled();
    const stale = createSnapshot(root, [NAME]);
    stale.read(NAME);
    writeFileSync(file, 'mine\n');
    write('first\n', stale);
    writeFileSync(file, 'mine again\n');

    write('second\n');

    expect(restoreJournal(journal)).toHaveLength(1);
    expect(readFileSync(file, 'utf8')).toBe('second\n');
  });
});
