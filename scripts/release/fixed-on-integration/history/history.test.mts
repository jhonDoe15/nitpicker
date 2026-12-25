import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { fixtureGit } from '../../../../core/diff/git/test-support/git-repository.mts';
import { localHistory } from './history.mts';

const root = mkdtempSync(path.join(tmpdir(), 'fixed-history-'));
const origin = path.join(root, 'origin');
const shallow = path.join(root, 'shallow');
const commits = { main: '', branch: '', merge: '' };

function pullRequest(number: number, mergeCommit: string, title = 'A title', branch = 'topic') {
  return { number, mergeCommit, title, branch };
}

function git(directory: string, ...args: string[]): string {
  return fixtureGit(directory, args).trim();
}

function commit(message: string): string {
  git(origin, 'commit', '--allow-empty', '-m', message);
  return git(origin, 'rev-parse', 'HEAD');
}

beforeAll(() => {
  git(root, 'init', '-q', '-b', 'main', origin);
  git(origin, 'commit', '--allow-empty', '-m', 'start');
  git(origin, 'checkout', '-q', '-b', 'rewritten');
  commit('rewritten work');
  git(origin, 'checkout', '-q', 'main');
  git(
    origin,
    'merge',
    '-q',
    '--no-ff',
    '-m',
    'Merge pull request #5 from o/claude/five',
    'rewritten',
  );
  commit('Squashed title (#1) (#8)');
  commit('Follow-up to it (#8)');
  commits.main = commit('Merge pull request #9 from o/not-a-merge');
  git(origin, 'update-ref', 'refs/remotes/origin/main', 'HEAD');
  git(origin, 'checkout', '-q', '-b', 'topic');
  commit('First change\n\nFixes #1');
  commits.branch = commit('Second change\n\nFixes #2');
  git(origin, 'checkout', '-q', '-b', 'integration', 'main');
  commit('unrelated\n\nFixes #3');
  git(origin, 'merge', '-q', '--no-ff', '-m', 'Merge pull request #7', 'topic');
  commits.merge = git(origin, 'rev-parse', 'HEAD');
  git(root, 'clone', '-q', '--depth', '1', `file://${origin}`, shallow);
});

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

describe('local history', () => {
  it('reads the messages a merge commit brought in, and nothing from before it', () => {
    const messages = localHistory(origin).messagesOfMerge(commits.merge, commits.branch);
    expect(messages?.map((message) => message.trim())).toEqual([
      'Second change\n\nFixes #2',
      'First change\n\nFixes #1',
    ]);
  });

  it('leaves a commit that is not a merge, or not in the clone, to the API', () => {
    const history = localHistory(origin);
    expect(history.messagesOfMerge(commits.branch, commits.branch)).toBeUndefined();
    expect(history.messagesOfMerge('0'.repeat(40), commits.branch)).toBeUndefined();
  });

  it('leaves a merge whose second parent is not the pull request head to the API', () => {
    const history = localHistory(origin);
    expect(history.messagesOfMerge(commits.merge, commits.main)).toBeUndefined();
  });

  it('knows which pull requests are on main by their merge commit', () => {
    const history = localHistory(origin);
    expect(history.onMain(pullRequest(3, commits.main))).toBe(true);
    expect(history.onMain(pullRequest(7, commits.merge))).toBe(false);
  });

  it.each([
    ['a merge of its branch', pullRequest(5, 'gone', 'Any', 'claude/five'), true],
    ['a commit with its title and number', pullRequest(8, 'gone', 'Squashed title (#1)'), true],
    ['a later commit with its title and number', pullRequest(8, 'gone', 'Follow-up to it'), true],
    ['only a merge of another branch', pullRequest(5, 'gone', 'Any', 'claude/other'), false],
    ['only another title with its number', pullRequest(8, 'gone', 'Different'), false],
    ['only its title with another number', pullRequest(2, 'gone', 'Squashed title'), false],
    ['no title to compare', pullRequest(8, 'gone', ''), false],
    ['no merge commit at all', pullRequest(2, ''), false],
    ['a merge subject on a plain commit', pullRequest(9, 'gone', 'Any', 'not-a-merge'), false],
    ['a merge that is not on main', pullRequest(7, 'gone'), false],
  ])('finds a rewritten pull request by %s', (_name, gone, expected) => {
    expect(localHistory(origin).onMain(gone)).toBe(expected);
  });

  it('refuses a shallow clone, where ancestry is wrong', () => {
    expect(() => localHistory(shallow)).toThrow('A full clone is needed');
  });
});
