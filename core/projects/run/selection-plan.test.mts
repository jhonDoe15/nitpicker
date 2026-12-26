import { describe, expect, it } from 'vitest';
import { writeFiles } from '../../diff/git/test-support/fixture-files.mts';
import { useGitFixtures } from '../../diff/git/test-support/git-repository.mts';
import { planMonorepo } from '../plan/inspect.mts';
import {
  selectionOf,
  submodulePaths,
  warnOfBasePlan,
  withRequestedAnalyzers,
} from './selection-plan.mts';
import type { MonorepoPlan, ProjectRow } from '../project-types.mts';

const git = useGitFixtures();

function plan(root: string): MonorepoPlan {
  const found = planMonorepo({ root });
  if (found === undefined) {
    throw new Error('expected a plan');
  }
  return found;
}

function row(path: string, selected: boolean): ProjectRow {
  return {
    project: {
      path,
      folder: path,
      absolute: path,
      repoPath: path,
      overlay: undefined,
      preset: 'typescript',
      sharedFiles: [],
    },
    selection: { path, selected },
  };
}

describe('the selection of a monorepo run', () => {
  it('reads the change against the base and leaves submodule files out of the rest', () => {
    const { root } = git.createGitRepository(
      {
        'nitpicker.config.json': '{"projects":["web","api"]}',
        '.gitmodules': '[submodule "v"]\n\tpath = vendor/lib\n',
        'web/package.json': '{}',
        'api/package.json': '{}',
      },
      { baseRef: 'base' },
    );
    writeFiles(root, { 'web/a.ts': '', 'readme.md': '' });

    const { rows, outside } = selectionOf(plan(root), {
      options: { all: false, staged: false, baseRef: 'base' },
      environment: {},
    });

    expect([rows.map(({ selection }) => selection.selected), outside]).toEqual([
      [true, false],
      ['readme.md'],
    ]);
  });

  it('puts the submodules under the folder of the monorepo', () => {
    const top: MonorepoPlan = {
      root: '/r',
      repositoryRoot: '/r',
      prefix: '.',
      rootConfig: {},
      source: 'declared',
      projects: [],
      undeclared: [],
    };

    expect([
      submodulePaths(top),
      submodulePaths({ ...top, submodules: ['lib'] }),
      submodulePaths({ ...top, prefix: 'apps', submodules: ['lib'] }),
    ]).toEqual([[], ['lib'], ['apps/lib']]);
  });

  it('skips a selected project that has none of the requested analyzers', () => {
    const rows = [row('a', true), row('b', true), row('c', false)];
    const analyzers = new Map([
      ['a', []],
      ['b', ['knip']],
      ['c', []],
    ]);

    expect([
      withRequestedAnalyzers(rows, new Map()),
      withRequestedAnalyzers(rows, analyzers).map(({ selection }) => selection),
    ]).toEqual([
      rows,
      [
        { path: 'a', selected: false, reason: 'has none of the requested analyzers' },
        { path: 'b', selected: true },
        { path: 'c', selected: false },
      ],
    ]);
  });
});

describe('a base whose project plan cannot be read', () => {
  it('is told once, with the reason, and a readable base says nothing', () => {
    const { root } = git.createGitRepository(
      { 'nitpicker.config.json': '{"projects":["gone"]}', 'web/package.json': '{}' },
      { baseRef: 'base' },
    );
    writeFiles(root, { 'nitpicker.config.json': '{"projects":["web"]}' });
    const written: string[] = [];
    const stderr = { write: (text: string) => written.push(text) };

    const { comparison } = selectionOf(plan(root), {
      options: { all: false, staged: false, baseRef: 'base' },
      environment: {},
    });
    warnOfBasePlan(comparison, stderr);
    warnOfBasePlan({ changed: [] }, stderr);

    expect(written).toEqual([
      'nitpicker: The base\'s project plan cannot be read (nitpicker.config.json: "projects" lists gone, which is not a folder under the base); settings from the base\'s projects list are ignored.\n',
    ]);
  });

  it('is not read when the change cannot touch the plan', () => {
    const { root } = git.createGitRepository(
      { 'nitpicker.config.json': '{"projects":["web"]}', 'web/a.ts': 'export {};\n' },
      { baseRef: 'base' },
    );
    writeFiles(root, { 'web/a.ts': 'export const a = 1;\n' });

    const { comparison } = selectionOf(plan(root), {
      options: { all: false, staged: false, baseRef: 'base' },
      environment: {},
    });

    expect(comparison.basePlanProblem).toBeUndefined();
    expect(comparison.basePlan).toEqual(plan(root));
  });
});
