import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../diff/git/test-support/git-repository.mts';
import { describeProject } from './project-entry.mts';
import type { ProjectEntry } from '../project-types.mts';

const git = useGitFixtures();

function described(files: Record<string, string>, entry: Omit<ProjectEntry, 'origin'>) {
  const root = git.createGitRepository(files, { prefix: 'nitpicker-entry-' }).root;
  return describeProject(
    { ...entry, origin: 'declared' },
    {
      root,
      repositoryRoot: root,
      prefix: '.',
      rootConfig: {},
      allPaths: [entry.folder ?? entry.path],
    },
  );
}

describe('a project of a monorepo', () => {
  it('has no overlay when the root project adds nothing', () => {
    expect(described({ 'readme.md': '' }, { path: '.' }).overlay).toBeUndefined();
  });

  it('gives a companion without a web folder no layout', () => {
    const project = described(
      { 'package.json': '{}' },
      { path: '.@typescript', folder: '.', preset: 'typescript' },
    );

    expect(project.overlay).toEqual({
      preset: 'typescript',
      declared: true,
      companion: true,
    });
  });

  it('gives a companion the web folders it has as its source roots', () => {
    const project = described(
      { 'package.json': '{}', 'frontend/a.ts': '' },
      { path: '.@typescript', folder: '.', preset: 'typescript' },
    );

    expect(project.overlay?.settings).toEqual({
      layout: { sourceRoots: ['frontend'], testRoots: ['frontend'] },
    });
  });

  it('names the base of the root config next to another one', () => {
    const { root } = git.createGitRepository({
      'web/nitpicker.config.json': '{"base":"main"}',
    });
    const context = { root, repositoryRoot: root, prefix: '.', allPaths: ['web'] };

    expect(() =>
      describeProject(
        { path: 'web', origin: 'declared' },
        { ...context, rootConfig: { base: 'develop' } },
      ),
    ).toThrow('the one of the root nitpicker.config.json ("develop") or --base.');
  });

  it('rejects a base of its own when the root config sets none', () => {
    expect(() =>
      described({ 'web/nitpicker.config.json': '{"base":"main"}' }, { path: 'web' }),
    ).toThrow(
      'web/nitpicker.config.json sets "base": "main", but a monorepo run compares every project ' +
        'with one base, the one of the root nitpicker.config.json (not set) or --base. ' +
        'Remove "base" from web/nitpicker.config.json, or set the same "base" in the root config',
    );
  });

  it('does not read a config outside the monorepo for nested projects', () => {
    expect(described({}, { path: '..', preset: 'python' }).path).toBe('..');
  });
});
