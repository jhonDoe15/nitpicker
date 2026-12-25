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

function git(directory: string, ...args: string[]): string {
  return fixtureGit(directory, args).trim();
}

function commit(message: string): string {
  git(origin, 'commit', '--allow-empty', '-m', message);
  return git(origin, 'rev-parse', 'HEAD');
}

beforeAll(() => {
  git(root, 'init', '-q', '-b', 'main', origin);
  commits.main = commit('start');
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

  it('knows which commits are on main', () => {
    const history = localHistory(origin);
    expect(history.onMain(commits.main)).toBe(true);
    expect(history.onMain(commits.merge)).toBe(false);
  });

  it('refuses a shallow clone, where ancestry is wrong', () => {
    expect(() => localHistory(shallow)).toThrow('A full clone is needed');
  });
});
