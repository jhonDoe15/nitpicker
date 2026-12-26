import { renameSync, rmSync, symlinkSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { writeFiles } from '../../../core/diff/git/test-support/fixture-files.mts';
import { fixtureGit } from '../../../core/diff/git/test-support/git-repository.mts';
import {
  ageTree,
  useProjectFixtures,
} from '../../../core/diff/git/test-support/projects/project-fixtures.mts';
import { projectFilePaths } from '../project-files.mts';
import { folderMarks } from './entry-digests.mts';
import { rootAddsOnlyIgnored } from './root-entries.mts';

const { gitProject } = useProjectFixtures();
const SOURCES = { 'README.md': '', 'src/a.ts': '' };

function relisted(
  before: Readonly<Record<string, string>>,
  replace: (root: string) => void,
): string[] {
  const root = gitProject({ ...SOURCES, ...before });
  ageTree(root);
  projectFilePaths(root);
  rmSync(path.join(root, 'x'), { recursive: true });
  replace(root);
  return projectFilePaths(root);
}

describe('a root entry replaced by another kind of entry with the same name', () => {
  it('lists the files of a folder that took the place of a file', () => {
    const files = relisted({ x: '' }, (root) => {
      writeFiles(root, { 'x/a.ts': '' });
    });

    expect(files).toEqual(['README.md', 'src/a.ts', 'x/a.ts']);
  });

  it('lists a file that took the place of a folder', () => {
    const files = relisted({ 'x/a.ts': '' }, (root) => {
      writeFiles(root, { x: '' });
    });

    expect(files).toEqual(['README.md', 'src/a.ts', 'x']);
  });

  it('no longer lists a file that a link took the place of', () => {
    const files = relisted({ x: '' }, (root) => {
      symlinkSync('README.md', path.join(root, 'x'));
    });

    expect(files).toEqual(['README.md', 'src/a.ts']);
  });

  it('lists a file that took the place of a folder with tracked files', () => {
    const root = gitProject({ ...SOURCES, 'x/a.ts': '' }, { tracked: ['x/a.ts'] });
    ageTree(root);
    projectFilePaths(root);
    rmSync(path.join(root, 'x'), { recursive: true });
    writeFiles(root, { x: '' });

    expect(projectFilePaths(root)).toEqual(['README.md', 'src/a.ts', 'x']);
  });

  it('lists a file that took the place of a folder with tracked files further down', () => {
    const root = gitProject({ ...SOURCES, 'x/y/a.ts': '' }, { tracked: ['x/y/a.ts'] });
    rmSync(path.join(root, 'x'), { recursive: true });
    writeFiles(root, { x: '' });

    expect(projectFilePaths(root)).toEqual(['README.md', 'src/a.ts', 'x']);
  });

  it('no longer lists the tracked files of a folder that a link to itself took the place of', () => {
    const root = gitProject({ ...SOURCES, 'x/y/a.ts': '' }, { tracked: ['x/y/a.ts'] });
    ageTree(root);
    projectFilePaths(root);
    rmSync(path.join(root, 'x'), { recursive: true });
    symlinkSync('x', path.join(root, 'x'));

    expect(projectFilePaths(root)).toEqual(['README.md', 'src/a.ts']);
  });

  it('fails instead of leaving out a tracked file that cannot be looked at', () => {
    const root = gitProject(SOURCES);
    const blob = fixtureGit(root, ['hash-object', '-w', 'README.md']).trim();
    const name = 'x'.repeat(300);
    fixtureGit(root, ['update-index', '--add', '--cacheinfo', `100644,${blob},${name}`]);

    expect(() => projectFilePaths(root)).toThrow('ENAMETOOLONG');
  });
});

it('lists the files of two root folders again when the folders swapped names', () => {
  const root = gitProject({ 'a/one.ts': '', 'b/two.ts': '' });
  ageTree(root);
  projectFilePaths(root);
  renameSync(path.join(root, 'a'), path.join(root, 'swap'));
  renameSync(path.join(root, 'b'), path.join(root, 'a'));
  renameSync(path.join(root, 'swap'), path.join(root, 'b'));

  expect(projectFilePaths(root)).toEqual(['a/two.ts', 'b/one.ts']);
});

it('lists a folder inside one that an unlisted ignore file started to ignore', () => {
  const root = gitProject({ '.gitignore': '.gitignore\n', 'a/b/one.ts': '', 'c.ts': '' });
  ageTree(root);
  projectFilePaths(root);
  writeFiles(root, { '.gitignore': '.gitignore\na/\n', 'a/b/two.ts': '' });

  expect(projectFilePaths(root)).toEqual(['c.ts']);
});

it('lists a repository whose ignore file is a link to itself', () => {
  const root = gitProject({ 'a.ts': '' });
  ageTree(root);
  symlinkSync('.gitignore', path.join(root, '.gitignore'));

  expect([projectFilePaths(root), projectFilePaths(root)]).toEqual([['a.ts'], ['a.ts']]);
});

it('keeps the listing when Git wrote a listed link as a plain file', () => {
  const root = gitProject({ ...SOURCES, x: 'README.md' });
  const tree = {
    files: ['README.md', 'src/a.ts', 'x'],
    links: new Set(['x']),
    submodules: new Set<string>(),
    gitPaths: [],
  };

  expect(
    rootAddsOnlyIgnored(
      root,
      { tree, folders: ['.', 'src'], rootFolders: folderMarks(root) },
      () => [],
    ),
  ).toBe(true);
});
