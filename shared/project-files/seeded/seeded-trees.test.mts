import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { writeFiles } from '../../../core/diff/git/test-support/fixture-files.mts';
import {
  ageTree,
  useProjectFixtures,
} from '../../../core/diff/git/test-support/projects/project-fixtures.mts';
import { fieldOf, parseJson, textOf } from '../../values/readers.mts';
import { projectFilePaths, seedRepositoryTree, seedUnlistedTree } from '../project-files.mts';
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
    expect(seededTree(root, loadTree)).toEqual(loadTree(root));
    expect(seededTree(path.join(root, 'src'), loadTree)).toBeUndefined();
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
    expect(seededTree(root, loadTree)?.files).toEqual(['README.md', 'src/a.ts', 'src/deep/b.ts']);
  });

  it('seeds nothing outside a repository', () => {
    const root = outsideGit(SOURCES);

    expect(seedRepositoryTree(root, path.join(temporaryRoot(), 'tree.json'))).toEqual({});
  });

  it('finds the files of a folder whose repository git cannot list', () => {
    const root = outsideGit(SOURCES);
    const files = projectFilePaths(root);
    const file = path.join(temporaryRoot(), 'tree.json');
    seedUnlistedTree(root, file);
    seedTreesFrom(file);

    expect(files).toHaveLength(Object.keys(SOURCES).length);
    expect(projectFilePaths(root)).toEqual(files);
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

  it('lists an unlisted seed when its repository is asked for, once for all processes', () => {
    const root = gitProject(SOURCES);
    const file = path.join(temporaryRoot(), 'tree.json');
    const logFile = path.join(temporaryRoot(), 'git.log');
    writeFileSync(logFile, '');
    tracedGit(logFile);
    seedUnlistedTree(path.join(root, 'src'), file);
    seedTreesFrom(file);

    expect(seededTree(path.join(root, 'src'), loadTree)).toBeUndefined();
    expect(gitCalls(logFile)).toEqual([]);

    const first = seededTree(root, loadTree);
    const listings = gitCalls(logFile).length;
    seedTreesFrom(file);

    expect(first?.files).toEqual(['README.md', 'src/a.ts', 'src/deep/b.ts']);
    expect(listings).toBeGreaterThan(0);
    expect(seededTree(root, loadTree)).toEqual(first);
    expect(gitCalls(logFile)).toHaveLength(listings);
  });

  it('leaves an unlisted seed that git cannot list to the caller', () => {
    const file = path.join(temporaryRoot(), 'tree.json');
    seedUnlistedTree(gitProject(SOURCES), file);
    const seed = readFileSync(file, 'utf8');
    seedTreesFrom(file);

    expect(seededTree(textOf(fieldOf(parseJson(seed), 'value')), () => undefined)).toBeUndefined();
    expect(readFileSync(file, 'utf8')).toBe(seed);
  });

  it('reads a seed without a top folder as the listing of no repository', () => {
    const file = path.join(temporaryRoot(), 'tree.json');
    writeFileSync(file, '{"kind":"file","value":"a.ts"}\n');
    seedTreesFrom(file);

    expect(seededTree('/repository', loadTree)).toBeUndefined();
    expect(seededTree('', loadTree)).toEqual({
      files: ['a.ts'],
      links: new Set(),
      submodules: new Set(),
      gitPaths: [],
    });
  });
});
