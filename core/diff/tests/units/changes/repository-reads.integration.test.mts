import { mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { readBlobTexts } from '../../../git/repository/blobs.mts';
import { captureWorkingTree } from '../../../git/repository/git.mts';
import { resolveBase } from '../../../git/repository/base-ref.mts';
import { recordOwner, removeStaleWorktrees } from '../../../git/worktrees/stale-worktrees.mts';
import { fixtureGit, useGitFixtures } from '../../../git/test-support/git-repository.mts';
import { temporaryRootMaker } from '../../../../test-support/temporary-roots.mts';

const { createGitRepository } = useGitFixtures();
const temporaryRoot = temporaryRootMaker('nitpicker-owner-');

describe('blobs read from a repository', () => {
  it('reads none where git has no repository', () => {
    const root = temporaryRoot();
    writeFileSync(path.join(root, '.git'), 'gitdir: missing');

    expect(readBlobTexts(root, ['HEAD:a'])).toStrictEqual(new Map());
  });

  it('reads none of the files a commit does not hold', () => {
    const { root, baseSha } = createGitRepository({ 'a.ts': 'a' });

    expect(readBlobTexts(root, [`${baseSha}:missing.ts`])).toStrictEqual(new Map());
  });
});

describe('a working tree without an index', () => {
  it('captures the files on disk', () => {
    const { root, baseSha } = createGitRepository({ 'a.ts': 'a' });
    rmSync(path.join(root, '.git', 'index'));

    const commit = captureWorkingTree(root, baseSha);

    expect(fixtureGit(root, ['show', `${commit}:a.ts`])).toBe('a');
  });
});

describe('a base that cannot be found', () => {
  it('says there is no remote and no local main', () => {
    const { root } = createGitRepository({ 'a.ts': 'a' });
    fixtureGit(root, ['branch', '-m', 'feature']);

    expect(() => resolveBase({ repositoryRoot: root, staged: false })).toThrow(
      /^No base found: no remote, and no local main or master\./u,
    );
  });
});

describe('the owner of a temporary worktree', () => {
  it('records a process that no longer has an identity', () => {
    const root = temporaryRoot();

    recordOwner(root, 2 ** 30);

    expect(readFileSync(path.join(root, 'owner'), 'utf8').split('\n').slice(0, 2)).toStrictEqual([
      String(2 ** 30),
      '',
    ]);
  });

  it('keeps a worktree whose owner record names no process', () => {
    const root = path.join(temporaryRoot(), 'owned-run');
    mkdirSync(root);
    writeFileSync(path.join(root, 'owner'), 'none');
    const commands: string[] = [];

    removeStaleWorktrees((args) => {
      commands.push(args.join(' '));
      return `worktree ${root}/tree\n`;
    }, 'owned-');

    expect(commands).toStrictEqual(['worktree list --porcelain']);
  });
});
