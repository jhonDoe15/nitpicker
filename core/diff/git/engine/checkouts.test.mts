import { execFileSync } from 'node:child_process';
import { existsSync, readdirSync, readFileSync, symlinkSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { engineEnvironment } from '../../../../shared/engine/engine-environment.config.mts';
import { findEngine } from '../../../../shared/engine/engine-binary.mts';
import { headCheckoutsRoot } from '../../../tooling/cache-folder/snapshot-worktree.mts';
import { acquireFileLock } from '../../../tooling/file-lock.mts';
import { addReusableHeadWorktree } from '../head-checkout/reusable-checkout.mts';
import { addTemporaryWorktree } from '../repository/worktree.mts';
import { writeFiles } from '../test-support/fixture-files.mts';
import { commit, fixtureGit, useGitFixtures } from '../test-support/git-repository.mts';
import { recordOwner } from '../worktrees/stale-worktrees.mts';

const { createGitRepository, temporaryRoot } = useGitFixtures();
const engine = findEngine(engineEnvironment());
const DEAD_PID = 2_147_483_000;

const FILES = {
  'root.txt': 'root\n',
  'app/beside.txt': 'beside\n',
  'app/one/kept.txt': 'kept\n',
  'app/two/left.txt': 'left\n',
  'other/left.txt': 'left\n',
};

type Answer = {
  readonly worktreeRoot: string;
  readonly temporaryRoot: string;
  readonly lock?: string;
  readonly warning?: string;
};

function engineAnswer(root: string, action: object): Answer {
  const requestFile = path.join(temporaryRoot('nitpicker-request-'), 'request.json');
  writeFileSync(requestFile, JSON.stringify({ root, owner: process.pid, ...action }));
  const output = execFileSync(engine ?? '', ['git-checkout', '--request', requestFile], {
    encoding: 'utf8',
    stdio: ['ignore', 'pipe', 'pipe'],
  });
  return JSON.parse(output) as Answer;
}

function filesIn(folder: string): string[] {
  return readdirSync(folder, { recursive: true, encoding: 'utf8' })
    .filter((entry) => !entry.startsWith('.git'))
    .toSorted();
}

function head(root: string): string {
  return fixtureGit(root, ['rev-parse', 'HEAD']).trim();
}

function worktreeCount(root: string): number {
  return fixtureGit(root, ['worktree', 'list']).trim().split('\n').length;
}

describe.skipIf(engine === undefined)('the temporary worktrees of the engine', () => {
  it.each([[[]], [['app/one']]])(
    'hold the files the TypeScript checks out with cone %j',
    (cone) => {
      const { root } = createGitRepository(FILES);
      const request = { commit: head(root), directoryName: 'base', cone };

      const ts = addTemporaryWorktree(root, { ...request, commitSha: request.commit });
      const added = engineAnswer(root, { action: 'add', ...request });

      expect(filesIn(added.worktreeRoot)).toEqual(filesIn(ts.worktreeRoot));
      expect(path.dirname(path.dirname(added.worktreeRoot))).toBe(path.dirname(ts.temporaryRoot));
      expect(readFileSync(path.join(added.temporaryRoot, 'owner'), 'utf8')).toBe(
        readFileSync(path.join(ts.temporaryRoot, 'owner'), 'utf8'),
      );
      ts.remove();
      expect(engineAnswer(root, { action: 'remove', ...added }).warning).toBe(undefined);
      expect(existsSync(added.temporaryRoot)).toBe(false);
      expect(worktreeCount(root)).toBe(1);
    },
  );

  it('are full checkouts when a link leaves the cone', () => {
    const { root } = createGitRepository(FILES);
    symlinkSync('../two/left.txt', path.join(root, 'app/one/link.txt'));
    commit(root, 'link');
    const request = { commit: head(root), directoryName: 'base', cone: ['app/one'] };

    const added = engineAnswer(root, { action: 'add', ...request });

    expect(filesIn(added.worktreeRoot)).toContain('other/left.txt');
    engineAnswer(root, { action: 'remove', ...added });
  });

  it('that a killed run left are removed by the next one', () => {
    const { root } = createGitRepository(FILES);
    const request = { commit: head(root), directoryName: 'base', commitSha: head(root) };
    const left = addTemporaryWorktree(root, request);
    recordOwner(left.temporaryRoot, DEAD_PID);

    const added = engineAnswer(root, { action: 'add', ...request });

    expect(existsSync(left.temporaryRoot)).toBe(false);
    engineAnswer(root, { action: 'remove', ...added });
  });
});

describe.skipIf(engine === undefined)('the head checkouts of the engine', () => {
  it('are the slots the TypeScript reuses, locked against it until removed', () => {
    const { root } = createGitRepository(FILES);
    const environment = { XDG_CACHE_HOME: temporaryRoot('nitpicker-cache-') };
    const request = { commit: head(root), directoryName: 'head' };
    const checkoutsRoot = headCheckoutsRoot(environment);
    const owner = process.ppid;
    const asked = { owner, action: 'head', ...request, checkoutsRoot };
    const reuse = () =>
      addReusableHeadWorktree(root, { ...request, commitSha: request.commit, environment });

    const first = engineAnswer(root, asked);
    const lock = first.lock ?? '';
    const taken = acquireFileLock(lock, { pid: 1 });
    const beside = reuse();

    expect(taken).toEqual({ acquired: false, holder: owner });
    expect(beside.worktreeRoot).not.toBe(first.worktreeRoot);
    writeFiles(first.worktreeRoot, { 'built.txt': 'built\n' });
    writeFiles(first.temporaryRoot, { leftover: 'x' });
    expect(engineAnswer(root, { owner, action: 'remove', ...first }).warning).toBe(undefined);
    expect(existsSync(lock)).toBe(false);
    expect(filesIn(first.worktreeRoot)).not.toContain('built.txt');
    expect(existsSync(path.join(first.temporaryRoot, 'leftover'))).toBe(false);
    beside.remove();

    const again = reuse();
    expect(again.worktreeRoot).toBe(first.worktreeRoot);
    const second = engineAnswer(root, { ...asked, held: [lock] });
    expect(second.worktreeRoot).toBe(beside.worktreeRoot);
    engineAnswer(root, { owner, action: 'remove', ...second });
    again.remove();
  });

  it('are temporary where no cache folder is given', () => {
    const { root } = createGitRepository(FILES);

    const added = engineAnswer(root, { action: 'head', commit: head(root), directoryName: 'head' });

    expect(added.lock).toBe(undefined);
    expect(path.basename(added.temporaryRoot).startsWith('nitpicker-diff-')).toBe(true);
    engineAnswer(root, { action: 'remove', ...added });
  });
});
