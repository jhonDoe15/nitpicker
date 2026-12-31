import path from 'node:path';
import { existsSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../../diff/git/test-support/git-repository.mts';
import { addTemporaryWorktree } from '../../../diff/git/repository/worktree.mts';
import { captureOutput } from '../../../diff/reporting/test-support/output-capture.mts';
import {
  headCheckoutsRoot,
  REUSABLE_HEAD_PREFIX,
} from '../../../tooling/cache-folder/snapshot-worktree.mts';
import type { PlanProject } from '../../project-types.mts';
import { monorepoCli } from '../test-support/monorepo-cli.mts';
import type { RunContext } from './project-rows.mts';
import { sharedCheckout, sharedCone, withSharedHead } from './shared-head.mts';

const { createGitRepository } = useGitFixtures();

const REPOSITORY = {
  'services/orders/settings.gradle': "rootProject.name = 'orders'\n",
  'services/billing/settings.gradle.kts': 'include("api")\n',
  'services/legacy/settings.gradle': "apply from: '../common.gradle'\n",
  'web/package.json': '{}\n',
};

type Build = Pick<PlanProject, 'preset' | 'javaBuildTool'>;

function sharer(root: string, repoPath: string, build: Build): PlanProject {
  return {
    path: repoPath,
    folder: repoPath,
    repoPath,
    absolute: path.join(root, repoPath),
    overlay: undefined,
    sharedFiles: [],
    ...build,
  };
}

function coneOf(folders: readonly string[], all = true, builds: readonly Build[] = []) {
  const repository = createGitRepository(REPOSITORY);
  const output = captureOutput();
  const cone = sharedCone(
    { repositoryRoot: repository.root, commitSha: repository.baseSha },
    folders.map((folder, index) =>
      sharer(repository.root, folder, builds[index] ?? { preset: 'java' }),
    ),
    { options: { all }, stderr: output.stderr },
  );
  return { cone, stderr: output.stderrText };
}

describe('the cone of a shared head checkout', () => {
  it('is the union of the sharers when every one is a self-contained Gradle build', () => {
    expect(coneOf(['services/orders', 'services/billing'])).toEqual({
      cone: ['services/orders', 'services/billing'],
      stderr: '',
    });
  });

  it('is a full checkout when one sharer is not a Gradle build', () => {
    expect(coneOf(['services/orders', 'web'])).toEqual({ cone: undefined, stderr: '' });
  });

  it('is a full checkout when one sharer is not a java preset or is built with Maven', () => {
    const both = ['services/orders', 'services/billing'];
    const java = { preset: 'java' };

    expect(coneOf(both, true, [java, { preset: 'kotlin' }]).cone).toBeUndefined();
    expect(
      coneOf(both, true, [java, { preset: 'java', javaBuildTool: 'maven' }]).cone,
    ).toBeUndefined();
    expect(coneOf(both, true, [java, { preset: 'java', javaBuildTool: 'gradle' }]).cone).toEqual(
      both,
    );
  });

  it('is a full checkout, with a note, when one sharer reads outside its folder', () => {
    expect(coneOf(['services/orders', 'services/legacy'])).toEqual({
      cone: undefined,
      stderr:
        'nitpicker: the head checkout of services/legacy is a full checkout because services/legacy/settings.gradle reads a path outside services/legacy\n',
    });
  });

  it('is a full checkout outside --all snapshots, which have no full-checkout retry', () => {
    expect(coneOf(['services/orders', 'services/billing'], false)).toEqual({
      cone: undefined,
      stderr: '',
    });
  });
});

describe('a shared checkout of a run', () => {
  function checkoutRows(rows: (root: string) => ReturnType<typeof sharedCheckout>) {
    const repository = createGitRepository(REPOSITORY);
    const output = captureOutput();
    const roots: string[] = [];
    const result = sharedCheckout(
      { repositoryRoot: repository.root, commitSha: repository.baseSha, directoryName: 'head' },
      { cli: { stderr: output.stderr } },
      (added) => {
        roots.push(added.worktreeRoot);
        return rows(added.worktreeRoot);
      },
    );
    return { result, roots, stderr: output.stderrText };
  }

  it('is removed once rows computed at once are returned', () => {
    const { result, roots, stderr } = checkoutRows(() => []);

    expect([result, roots.map((root) => existsSync(root)), stderr]).toEqual([[], [false], '']);
  });

  it('warns when the checkout could not be removed', () => {
    const repository = createGitRepository(REPOSITORY);
    const output = captureOutput();

    void sharedCheckout(
      { repositoryRoot: repository.root, commitSha: repository.baseSha, directoryName: 'head' },
      {
        cli: { stderr: output.stderr },
        add: (repositoryRoot, request) => {
          const added = addTemporaryWorktree(repositoryRoot, request);
          function remove(): string {
            added.remove();
            return 'left behind';
          }
          return { ...added, remove };
        },
      },
      () => [],
    );

    expect(output.stderrText).toBe('nitpicker: left behind\n');
  });

  it('is removed once rows computed later are settled', async () => {
    const { result, roots } = checkoutRows(() => Promise.resolve([]));

    expect(existsSync(roots[0] ?? '')).toBe(true);
    expect(await result).toEqual([]);
    expect(existsSync(roots[0] ?? '')).toBe(false);
  });

  it('is removed when the rows cannot be computed', () => {
    const roots: string[] = [];
    const repository = createGitRepository(REPOSITORY);

    expect(() =>
      sharedCheckout(
        { repositoryRoot: repository.root, commitSha: repository.baseSha, directoryName: 'head' },
        { cli: { stderr: captureOutput().stderr } },
        (added) => {
          roots.push(added.worktreeRoot);
          throw new Error('no rows');
        },
      ),
    ).toThrow('no rows');
    expect(existsSync(roots[0] ?? '')).toBe(false);
  });

  it('reuses the same head checkout folder across full withSharedHead runs', async () => {
    const repository = createGitRepository(REPOSITORY);
    const cache = createGitRepository({}).root;
    const output = captureOutput();
    const sharers = [
      sharer(repository.root, 'services/orders', { preset: 'java' }),
      sharer(repository.root, 'web', { preset: 'typescript' }),
    ];
    const seen: string[] = [];
    const context: RunContext = {
      cli: {
        ...monorepoCli({ all: true, staged: false }, output.stderr),
        environment: { XDG_CACHE_HOME: cache },
      },
      runProject: () => 0,
      outputRoot: cache,
      comparison: { changed: [] },
      analyzers: new Map(),
    };

    await withSharedHead({ repositoryRoot: repository.root, sharers }, context, (shared) => {
      seen.push(shared.sharedHead?.worktree.root ?? '');
      return Promise.resolve([]);
    });
    await withSharedHead({ repositoryRoot: repository.root, sharers }, context, (shared) => {
      seen.push(shared.sharedHead?.worktree.root ?? '');
      return Promise.resolve([]);
    });

    expect(seen).toHaveLength(2);
    const checkouts = headCheckoutsRoot({ XDG_CACHE_HOME: cache }) ?? '';
    expect(path.relative(checkouts, seen[0] ?? '').split(path.sep)).toEqual([
      expect.stringMatching(/^[0-9a-f]{16}$/u),
      REUSABLE_HEAD_PREFIX,
      'head',
    ]);
    expect(seen[1]).toBe(seen[0]);
  });
});
