import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../diff/git/test-support/git-repository.mts';
import { removeTrackedTemporaryPaths } from '../../tooling/temporary-files.mts';
import { createJournal, journalWriter } from '../dry-run/journal.mts';
import { decodedFixed } from '../dry-run/journal-types.mts';
import { createSnapshot } from '../engine/edits/snapshot.mts';
import { restoreFiles } from '../verify/tree-states.mts';
import { interruptGuard, puttingBackOnExit } from './interrupt-guard.mts';

const { temporaryRoot } = useGitFixtures();

const NAME = 'a.txt';

function journaled({ existing = true } = {}) {
  const root = temporaryRoot('nitpicker-interrupt-restore-');
  const file = path.join(root, NAME);
  if (existing) {
    writeFileSync(file, 'before\n');
  }
  const journal = createJournal(root);
  function write(text: string) {
    journalWriter(journal).apply(createSnapshot(root, existing ? [NAME] : []), [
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
  return { file, journal, write };
}

function exitDuring(journal: ReturnType<typeof createJournal>, work: () => void) {
  return puttingBackOnExit(journal, () => {
    work();
    removeTrackedTemporaryPaths();
    return Promise.resolve();
  });
}

describe('putting files back when --fix is stopped', () => {
  it('restores what was written when the process exits during the fix step', async () => {
    const { file, journal, write } = journaled();

    await exitDuring(journal, () => {
      write('first\n');
    });

    expect(readFileSync(file, 'utf8')).toBe('before\n');
  });

  it('leaves a file edited after it was written', async () => {
    const { file, journal, write } = journaled();

    await exitDuring(journal, () => {
      write('first\n');
      writeFileSync(file, 'mine\n');
    });

    expect(readFileSync(file, 'utf8')).toBe('mine\n');
  });

  it('touches nothing when nothing was written', async () => {
    const { file, journal } = journaled();

    await exitDuring(journal, () => {
      writeFileSync(file, 'mine\n');
    });

    expect(readFileSync(file, 'utf8')).toBe('mine\n');
  });

  it('names a file it could not restore when a tool was interrupted', async () => {
    const { file, journal, write } = journaled();
    const guard = interruptGuard();
    write('first\n');
    writeFileSync(file, 'mine\n');
    const run = guard.executor(() => ({ status: 130 }));
    const invocation = {
      operation: 'fix-tools',
      command: 'tool',
      args: [],
      cwd: undefined,
      input: undefined,
    };

    expect(() => run({ ...invocation, acceptedStatuses: [0], environment: {} })).toThrow(
      'fix-tools was interrupted',
    );

    await expect(guard.settle(new Error('later'), journal)).rejects.toThrow(
      `could not restore ${file}: changed while --fix ran, left as is`,
    );
  });

  it('passes on an error that no interrupt caused', async () => {
    await expect(interruptGuard().settle(new Error('unrelated'))).rejects.toThrow('unrelated');
  });

  it('removes a created file again after it was rolled back and written once more', async () => {
    const { file, journal, write } = journaled({ existing: false });
    write('first\n');
    restoreFiles(journal, [NAME]);

    await exitDuring(journal, () => {
      write('second\n');
    });

    expect(existsSync(file)).toBe(false);
  });

  it('reads a saved mark of an outside edit back', () => {
    expect(decodedFixed({ edited: true })).toEqual({ edited: true });
  });
});
