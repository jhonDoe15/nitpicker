import { describe, expect, it, vi } from 'vitest';
import { useGitFixtures } from '../../../diff/git/test-support/git-repository.mts';
import { extrasOf, runRowsInTurn, type RunContext } from './project-rows.mts';
import { monorepoCli } from '../test-support/monorepo-cli.mts';
import type { PlanProject } from '../../project-types.mts';

const git = useGitFixtures();
const PROJECT: PlanProject = {
  path: 'web',
  folder: 'web',
  absolute: '/repo/web',
  repoPath: 'web',
  overlay: undefined,
  preset: 'typescript',
  sharedFiles: [],
};

function contextOf(runProject: RunContext['runProject']): {
  readonly context: RunContext;
  readonly errors: () => string;
} {
  const written: string[] = [];
  const stderr = { write: (text: string) => written.push(text) };
  return {
    context: {
      cli: monorepoCli({}, stderr),
      runProject,
      outputRoot: git.temporaryRoot('nitpicker-rows-'),
      comparison: { changed: [] },
      analyzers: new Map(),
    },
    errors: () => written.join(''),
  };
}

describe('projects run one after another', () => {
  it('reports the message of a run that fails', async () => {
    const { context, errors } = contextOf(() => Promise.reject(new Error('broke')));

    await runRowsInTurn(
      [{ project: PROJECT, selection: { path: 'web', selected: true } }],
      context,
    );

    expect(errors()).toBe('nitpicker failed in web: broke\n');
  });

  it('reports a run that throws something other than an error', async () => {
    const { context, errors } = contextOf(vi.fn().mockRejectedValue('out of luck'));

    const [row] = await runRowsInTurn(
      [{ project: PROJECT, selection: { path: 'web', selected: true } }],
      context,
    );

    expect([row?.outcome?.error, errors()]).toEqual([
      'out of luck',
      'nitpicker failed in web: out of luck\n',
    ]);
  });
});

describe('what a project run takes from the plan', () => {
  it('asks only for the analyzers chosen for the project', () => {
    const comparison = { changed: [] };

    expect([
      extrasOf(PROJECT, { comparison, analyzers: new Map([['web', ['knip']]]) }).options,
      extrasOf(PROJECT, { comparison, analyzers: new Map() }).options,
    ]).toEqual([{ analyzerNames: ['knip'] }, {}]);
  });

  it('hands the compared commits only to a project that shares the head checkout', () => {
    const resolved = {
      requestedBaseRef: 'main',
      resolvedBaseSha: 'a',
      mergeBaseSha: 'b',
      headSha: 'c',
    };
    const worktree = { root: '/head', repositoryRoot: '/repo', commitSha: 'd', lockPath: '/lock' };
    const run = {
      comparison: { changed: [], resolved },
      analyzers: new Map<string, readonly string[]>(),
      sharedHead: { worktree, sharers: new Set(['web']) },
    };

    expect(extrasOf(PROJECT, run).cli.sharedComparison).toBe(resolved);
    expect(extrasOf({ ...PROJECT, path: 'own' }, run).cli.sharedComparison).toBeUndefined();
  });
});
