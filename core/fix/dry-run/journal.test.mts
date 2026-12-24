import { existsSync, mkdirSync, readFileSync, symlinkSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../diff/git/test-support/git-repository.mts';
import { writeFiles } from '../../diff/git/test-support/fixture-files.mts';
import { messageOf, parseJson } from '../../../shared/values/readers.mts';
import { createSnapshot } from '../test-support/engine-views.mts';
import { dryRun } from './dry-run.mts';
import { createJournal, journalWriter } from './journal.mts';
import { journalPath, recoverInterruptedRun, saveJournal } from './journal-file.mts';
import { unifiedPatch } from './patch.mts';
import { restoreJournal, restoreUnlessEdited } from './restore.mts';
import type { JournalEntry } from './journal-types.mts';
import { removeTrackedTemporaryPaths } from '../../tooling/temporary-files.mts';

const { createGitRepository, temporaryRoot } = useGitFixtures();

const FINDING = { tool: 'demo', rule: 'x', path: 'a.txt', line: 1 };

function project(files: Readonly<Record<string, string>> = { 'a.txt': 'one\n' }) {
  const root = temporaryRoot('nitpicker-journal-');
  writeFiles(root, files);
  return root;
}

function read(root: string, name: string) {
  return readFileSync(path.join(root, name), 'utf8');
}

function applied(root: string, names: readonly string[], ...entries: readonly JournalEntry[]) {
  const journal = createJournal(root);
  const result = journalWriter(journal).apply(createSnapshot(root, names), entries, 'demo-fix');
  return { journal, result };
}

function failureOf(text: string): string {
  try {
    parseJson(text);
    return 'parsed';
  } catch (error) {
    return messageOf(error);
  }
}

describe('journalWriter', () => {
  it('records no original for a folder or a symbolic link', () => {
    const root = project();
    mkdirSync(path.join(root, 'folder'));
    const { journal } = applied(root, [], {
      fix: { edits: [{ type: 'write', path: 'folder', text: 'x' }] },
    });
    symlinkSync(path.join(root, 'a.txt'), path.join(root, 'link.txt'));
    const linked = applied(root, [], {
      recipe: 'r',
      safety: 'safe',
      fix: { edits: [{ type: 'replace', path: 'link.txt', start: 0, end: 0, text: 'x' }] },
    });

    expect([journal.originals, linked.journal.originals]).toEqual([new Map(), new Map()]);
  });
  it('lists the index of a path once when two fixes untrack it', () => {
    const { root } = createGitRepository({ 'a.txt': 'one\n' });
    const untrack: JournalEntry = { fix: { edits: [{ type: 'untrack', path: 'a.txt' }] } };

    const { journal } = applied(root, [], untrack, untrack);

    expect([...journal.indexListings.keys()]).toEqual(['a.txt']);
  });
  it('records an edit of a file that is not there yet and a recipe fix without a finding', () => {
    const root = project();
    const { journal, result } = applied(root, ['a.txt'], {
      recipe: 'r',
      safety: 'safe',
      fix: {
        alsoFixes: [FINDING, FINDING],
        edits: [{ type: 'write', path: 'a.txt', text: 'two\n' }],
      },
    });
    const missing = applied(root, [], {
      recipe: 'r',
      safety: 'safe',
      fix: { edits: [{ type: 'replace', path: 'gone.txt', start: 0, end: 0, text: 'x' }] },
    });

    expect([result.errors, missing.result.changedMeanwhile]).toEqual([[], ['gone.txt']]);
    expect(journal.events.map(({ alsoFindings }) => alsoFindings)).toEqual([[FINDING]]);
  });
});

describe('the record of an interrupted dry run', () => {
  it('removes a file the run created in an existing folder', () => {
    const root = project();
    const journal = createJournal(root);
    const created = path.join(root, 'new.txt');
    journal.originals.set(created, {});
    writeFileSync(created, 'left behind');
    saveJournal(journalPath(root), journal);

    expect(recoverInterruptedRun(root)).toEqual([
      '--fix --dry-run first put back the files an interrupted dry run left changed (1 recorded)',
    ]);
    expect(existsSync(created)).toBe(false);
  });
  it('is dropped with a note when it cannot be read', () => {
    const root = project();
    writeFileSync(journalPath(root), '{');

    expect(recoverInterruptedRun(root)).toEqual([
      `--fix --dry-run ignored an unreadable record of an interrupted run: ${failureOf('{')}`,
    ]);
    expect(existsSync(journalPath(root))).toBe(false);
  });
});

describe('restoring', () => {
  it('puts back a changed file when nothing says what the fix left in it', () => {
    const root = project({ 'a.txt': 'changed\n' });
    const file = path.join(root, 'a.txt');

    expect(restoreUnlessEdited(file, { bytes: Buffer.from('one\n'), mode: 0o644 }, undefined)).toBe(
      true,
    );
    expect(read(root, 'a.txt')).toBe('one\n');
  });
  it('keeps a created folder that holds another file', () => {
    const root = project({ 'made/theirs.txt': 'theirs\n' });
    const journal = createJournal(root);
    journal.originals.set(path.join(root, 'made/ours.txt'), {
      createdUnder: path.join(root, 'made'),
    });

    expect(restoreJournal(journal)).toEqual([]);
    expect(read(root, 'made/theirs.txt')).toBe('theirs\n');
  });
  it('does not swallow a failure to remove a created folder', () => {
    const root = project();
    const journal = createJournal(root);
    journal.originals.set(path.join(root, 'a.txt/x'), { createdUnder: path.join(root, 'a.txt') });

    expect(() => restoreJournal(journal)).toThrow('ENOTDIR');
  });
});

describe('dryRun', () => {
  it('fails when a file it fixed was edited meanwhile', async () => {
    const root = project();
    const journal = createJournal(root);
    const file = path.join(root, 'a.txt');

    await expect(
      dryRun({
        repositoryRoot: root,
        journal,
        run: () => {
          journalWriter(journal).apply(createSnapshot(root, ['a.txt']), [
            { fix: { edits: [{ type: 'write', path: 'a.txt', text: 'two\n' }] } },
          ]);
          writeFileSync(file, 'theirs\n');
          return Promise.resolve('done');
        },
      }),
    ).rejects.toThrow(
      `--fix --dry-run could not restore ${file}: changed while the dry run ran, left as is`,
    );
  });
});

describe('a dry run that is stopped before it ends', () => {
  it.each([
    ['puts the files back', 'two\n', 'one\n'],
    ['leaves a file someone else edited', 'theirs\n', 'theirs\n'],
  ])('%s', async (_name, meanwhile, left) => {
    const root = project();
    const journal = createJournal(root);
    const file = path.join(root, 'a.txt');
    const contents: string[] = [];

    const running = dryRun({
      repositoryRoot: root,
      journal,
      run: () => {
        journalWriter(journal).apply(createSnapshot(root, ['a.txt']), [
          { fix: { edits: [{ type: 'write', path: 'a.txt', text: 'two\n' }] } },
        ]);
        writeFileSync(file, meanwhile);
        removeTrackedTemporaryPaths();
        contents.push(read(root, 'a.txt'));
        return Promise.reject(new Error('stopped'));
      },
    });

    await expect(running).rejects.toThrow(
      /^--fix --dry-run could not restore .*a\.txt: changed while the dry run ran, left as is$/u,
    );
    expect(contents).toEqual([left]);
  });
});

describe('unifiedPatch', () => {
  const changes = [{ name: 'a.txt', before: undefined, after: undefined }];
  const ended = (status: number, error?: Error) => () => ({
    pid: 1,
    output: [],
    signal: null,
    status,
    stdout: Buffer.alloc(0),
    stderr: Buffer.from('bad'),
    ...(error === undefined ? {} : { error }),
  });

  it.each([
    [ended(0, new Error('spawn git ENOENT')), 'spawn git ENOENT'],
    [ended(2), 'git diff failed while building fix.patch: bad'],
  ])('fails when git diff does', (spawn, message) => {
    expect(() => unifiedPatch(changes, spawn)).toThrow(message);
  });
});
