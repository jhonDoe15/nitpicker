import { execFile } from 'node:child_process';
import {
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  symlinkSync,
  utimesSync,
  writeFileSync,
} from 'node:fs';
import path from 'node:path';
import { promisify } from 'node:util';
import { describe, expect, it } from 'vitest';
import { headCheckoutsRoot } from '../../../tooling/cache-folder/snapshot-worktree.mts';
import { acquireFileLock } from '../../../tooling/file-lock.mts';
import { addReusableHeadWorktree } from '../head-checkout/reusable-checkout.mts';
import { addTemporaryWorktree, TEMPORARY_WORKTREE_PREFIX } from '../repository/worktree.mts';
import { writeFiles } from '../test-support/fixture-files.mts';
import { commit, fixtureGit, useGitFixtures } from '../test-support/git-repository.mts';
import { recordOwner } from '../worktrees/stale-worktrees.mts';
import { askEngine, engine, requestFileIn } from './engine-command.mts';
import { fieldOf, textOf } from '../../../../shared/values/readers.mts';

const { createGitRepository, temporaryRoot } = useGitFixtures();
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

function requestOf(root: string, action: object): string {
  const request = { root, owner: process.pid, ...action };
  return requestFileIn(temporaryRoot('nitpicker-request-'), request);
}

function checkoutOf(answer: unknown): Answer {
  const lock = fieldOf(answer, 'lock');
  const warning = fieldOf(answer, 'warning');
  return {
    worktreeRoot: textOf(fieldOf(answer, 'worktreeRoot')),
    temporaryRoot: textOf(fieldOf(answer, 'temporaryRoot')),
    ...(typeof lock === 'string' && { lock }),
    ...(typeof warning === 'string' && { warning }),
  };
}

function engineAnswer(root: string, action: object): Answer {
  const request = { root, owner: process.pid, ...action };
  return checkoutOf(askEngine('git-checkout', temporaryRoot('nitpicker-request-'), request));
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
    const second = engineAnswer(root, asked);
    expect(second.worktreeRoot).toBe(beside.worktreeRoot);
    engineAnswer(root, { owner, action: 'remove', ...second });
    again.remove();
  });

  it('are temporary where no cache folder is given', () => {
    const { root } = createGitRepository(FILES);

    const added = engineAnswer(root, { action: 'head', commit: head(root), directoryName: 'head' });

    expect(added.lock).toBe(undefined);
    expect(path.basename(added.temporaryRoot).startsWith(TEMPORARY_WORKTREE_PREFIX)).toBe(true);
    engineAnswer(root, { action: 'remove', ...added });
  });
});

function headRequest(root: string): {
  readonly action: string;
  readonly commit: string;
  readonly directoryName: string;
  readonly checkoutsRoot: string;
} {
  const checkoutsRoot = temporaryRoot('nitpicker-checkouts-');
  return { action: 'head', commit: head(root), directoryName: 'head', checkoutsRoot };
}

describe.skipIf(engine === undefined)('a reusable head checkout of the engine', () => {
  it('is updated to the next commit and cleaned', () => {
    const { root } = createGitRepository(FILES);
    const asked = headRequest(root);
    const first = engineAnswer(root, asked);
    writeFiles(first.worktreeRoot, { 'root.txt': 'dirty\n', 'new.txt': 'new\n' });
    engineAnswer(root, { action: 'remove', ...first });
    writeFiles(root, { 'root.txt': 'second\n' });
    commit(root, 'second');

    const second = engineAnswer(root, { ...asked, commit: head(root) });

    expect(second.worktreeRoot).toBe(first.worktreeRoot);
    expect(readFileSync(path.join(second.worktreeRoot, 'root.txt'), 'utf8')).toBe('second\n');
    expect(filesIn(second.worktreeRoot)).not.toContain('new.txt');
    engineAnswer(root, { action: 'remove', ...second });
  });

  it('is left alone by a removal after another owner took it', () => {
    const { root } = createGitRepository(FILES);
    const asked = headRequest(root);
    const first = engineAnswer(root, asked);
    engineAnswer(root, { action: 'remove', ...first });
    const other = engineAnswer(root, { ...asked, owner: process.ppid });
    writeFiles(other.worktreeRoot, { 'built.txt': 'built\n' });

    engineAnswer(root, { action: 'remove', ...first });

    expect(filesIn(other.worktreeRoot)).toContain('built.txt');
    engineAnswer(root, { owner: process.ppid, action: 'remove', ...other });
  });

  it('goes to one of the requests made at once by one owner', async () => {
    const { root } = createGitRepository(FILES);
    const asked = headRequest(root);
    const run = promisify(execFile);

    const outputs = await Promise.all(
      [1, 2, 3].map(() =>
        run(String(engine), ['git-checkout', '--request', requestOf(root, asked)], {
          timeout: 60_000,
        }),
      ),
    );

    const answers = outputs.map(({ stdout }) => checkoutOf(JSON.parse(stdout)));
    expect(new Set(answers.map((answer) => answer.worktreeRoot)).size).toBe(answers.length);
    for (const answer of answers) {
      engineAnswer(root, { action: 'remove', ...answer });
    }
  });

  it.each([[`${String(DEAD_PID)}\n`], [Buffer.from([255])]])(
    'takes over the lock %j that no live process holds',
    (left) => {
      const { root } = createGitRepository(FILES);
      const asked = headRequest(root);
      const first = engineAnswer(root, asked);
      const lock = first.lock ?? '';
      engineAnswer(root, { action: 'remove', ...first });
      writeFileSync(lock, left);
      writeFileSync(path.join(asked.checkoutsRoot, 'folders.lock'), left);

      const second = engineAnswer(root, asked);

      expect(second.lock).toBe(lock);
      engineAnswer(root, { action: 'remove', ...second });
    },
  );

  it('retires the folder of a repository that is gone', () => {
    const { root } = createGitRepository(FILES);
    const asked = headRequest(root);
    const old = path.join(asked.checkoutsRoot, '0123456789abcdef');
    mkdirSync(old);
    writeFileSync(path.join(old, 'source-folder'), path.join(asked.checkoutsRoot, 'gone'));
    utimesSync(old, new Date(0), new Date(0));

    const added = engineAnswer(root, asked);

    expect(existsSync(old)).toBe(false);
    expect(existsSync(`${old}.unused`)).toBe(false);
    engineAnswer(root, { action: 'remove', ...added });
  });
});
