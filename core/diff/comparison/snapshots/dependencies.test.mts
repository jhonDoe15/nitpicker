import { existsSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it, vi } from 'vitest';
import { PACKAGE_ROOT } from '../../../tooling/tool-resolution.mts';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { temporaryRootMaker } from '../../../test-support/temporary-roots.mts';
import { useGitFixtures } from '../../git/test-support/git-repository.mts';
import {
  headCheckoutsRoot,
  REUSABLE_HEAD_PREFIX,
} from '../../../tooling/cache-folder/snapshot-worktree.mts';
import { prepareShared } from './dependencies.mts';
import { readSnapshotLayout, withSnapshotRoots } from './layout.mts';

const project = useTempProjects('nitpicker-shared-dependencies-');
const temporaryRoot = temporaryRootMaker('nitpicker-snapshot-roots-');
const { createGitRepository } = useGitFixtures();

describe('prepareShared', () => {
  it('prepares a shared side under its lock and leaves removal to its owner', () => {
    const manifests = {
      'package.json': '{"name":"fixture"}\n',
      'package-lock.json': '{"name":"fixture","lockfileVersion":3}\n',
    };
    const live = project({ ...manifests, 'node_modules/demo/index.js': '' });
    const snapshot = project(manifests);
    const lockPath = path.join(project({}), 'dependencies.lock');

    const prepared = prepareShared(
      { projectRoot: snapshot, liveProjectRoot: live, toolRoot: PACKAGE_ROOT },
      { lockPath, commitSha: 'head', root: snapshot },
      'base',
    );

    expect(prepared).toBeUndefined();
    expect(existsSync(path.join(snapshot, 'node_modules/demo/index.js'))).toBe(true);
    expect(existsSync(lockPath)).toBe(false);
  });
});

describe('withSnapshotRoots', () => {
  it('uses a reusable head checkout and temporary base worktree when nothing is shared', async () => {
    const repository = createGitRepository({ 'app/index.ts': 'export const a = 1;\n' });
    const cache = temporaryRoot();
    const settings = {
      repositoryRoot: repository.root,
      projectRelativePath: 'app',
      warn: vi.fn(),
      environment: { XDG_CACHE_HOME: cache },
    };
    const comparison = { mergeBaseSha: repository.baseSha, headSha: repository.baseSha };
    const layout = readSnapshotLayout(settings, comparison);

    const roots = await withSnapshotRoots({ settings, comparison, layout }, (resolved) =>
      Promise.resolve(resolved),
    );

    expect(roots.sharedBase).toBeUndefined();
    expect(roots.sharedHead).toBeUndefined();
    const checkouts = headCheckoutsRoot({ XDG_CACHE_HOME: cache }) ?? '';
    expect(path.relative(checkouts, roots.headSnapshotRoot).split(path.sep)).toEqual([
      expect.stringMatching(/^[0-9a-f]{16}$/u),
      REUSABLE_HEAD_PREFIX,
      'head',
      'app',
    ]);
    expect(existsSync(roots.baseProjectRoot)).toBe(false);
  });

  it('reuses matching shared base and head worktrees without creating new ones', async () => {
    const repository = createGitRepository({ 'app/index.ts': 'export const a = 1;\n' });
    const sharedBase = {
      root: temporaryRoot(),
      commitSha: repository.baseSha,
      lockPath: '/tmp/b.lock',
    };
    const sharedHead = {
      root: temporaryRoot(),
      commitSha: repository.baseSha,
      lockPath: '/tmp/h.lock',
    };
    const settings = {
      repositoryRoot: repository.root,
      projectRelativePath: 'app',
      sharedBaseWorktree: sharedBase,
      sharedHeadWorktree: sharedHead,
    };
    const comparison = { mergeBaseSha: repository.baseSha, headSha: repository.baseSha };
    const layout = readSnapshotLayout(settings, comparison);

    const roots = await withSnapshotRoots({ settings, comparison, layout }, (resolved) =>
      Promise.resolve(resolved),
    );

    expect(roots).toEqual({
      baseProjectRoot: path.join(sharedBase.root, 'app'),
      headSnapshotRoot: path.join(sharedHead.root, 'app'),
      sharedBase,
      sharedHead,
    });
  });
});
