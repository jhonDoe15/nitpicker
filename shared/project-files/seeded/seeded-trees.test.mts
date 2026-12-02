import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { writeFiles } from '../../../core/diff/git/test-support/fixture-files.mts';
import {
  ageTree,
  useProjectFixtures,
} from '../../../core/diff/git/test-support/projects/project-fixtures.mts';
import { projectFilePaths, seedRepositoryTree } from '../project-files.mts';
import { loadTree } from '../repository-listing.mts';
import { SEEDED_TREE_VARIABLE, seedTreesFrom, seededTree } from './seeded-trees.mts';

const { temporaryRoot, outsideGit, gitProject, tracedGit } = useProjectFixtures();

afterEach(() => {
  seedTreesFrom(undefined);
});

const SOURCES = { 'src/a.ts': '', 'src/deep/b.ts': '', 'README.md': '' };

function gitCalls(logFile: string): string[] {
  return readFileSync(logFile, 'utf8')
    .split('\n')
    .filter((line) => line.includes('built-in: git'));
}

describe('seeded repository trees', () => {
  it('writes the listing of the repository a folder belongs to', () => {
    const root = gitProject(SOURCES);
    const file = path.join(temporaryRoot(), 'tree.json');

    expect(seedRepositoryTree(path.join(root, 'src'), file)).toEqual({
      [SEEDED_TREE_VARIABLE]: file,
    });
    seedTreesFrom(file);
    expect(seededTree(root)).toEqual(loadTree(root));
    expect(seededTree(path.join(root, 'src'))).toBeUndefined();
  });

  it('seeds many stages of one run from a single git listing', () => {
    const root = gitProject(SOURCES);
    ageTree(root);
    const logFile = path.join(temporaryRoot(), 'git.log');
    writeFileSync(logFile, '');
    tracedGit(logFile);
    seedRepositoryTree(path.join(root, 'src'), path.join(temporaryRoot(), 'first.json'));
    const afterFirst = gitCalls(logFile).length;

    const second = path.join(temporaryRoot(), 'second.json');
    seedRepositoryTree(path.join(root, 'src', 'deep'), second);

    expect(afterFirst).toBeGreaterThan(0);
    expect(gitCalls(logFile)).toHaveLength(afterFirst);
    seedTreesFrom(second);
    expect(seededTree(root)?.files).toEqual(['README.md', 'src/a.ts', 'src/deep/b.ts']);
  });

  it('seeds nothing outside a repository', () => {
    const root = outsideGit(SOURCES);

    expect(seedRepositoryTree(root, path.join(temporaryRoot(), 'tree.json'))).toEqual({});
  });

  it('lists the files of a seeded repository without running git, even after folders change', () => {
    const root = gitProject(SOURCES);
    const file = path.join(temporaryRoot(), 'tree.json');
    seedRepositoryTree(root, file);
    const logFile = path.join(temporaryRoot(), 'git.log');
    writeFileSync(logFile, '');
    tracedGit(logFile);
    seedTreesFrom(file);

    const before = projectFilePaths(path.join(root, 'src'));
    writeFiles(root, { 'src/deep/c.ts': '' });

    expect(before).toEqual(['a.ts', 'deep/b.ts']);
    expect(projectFilePaths(path.join(root, 'src'))).toEqual(before);
    expect(gitCalls(logFile)).toEqual([]);
  });

  it('reads a seed without a top folder as the listing of no repository', () => {
    const file = path.join(temporaryRoot(), 'tree.json');
    writeFileSync(file, '{"kind":"file","value":"a.ts"}\n');
    seedTreesFrom(file);

    expect(seededTree('/repository')).toBeUndefined();
    expect(seededTree('')).toEqual({
      files: ['a.ts'],
      links: new Set(),
      submodules: new Set(),
      gitPaths: [],
    });
  });
});
