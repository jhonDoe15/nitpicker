import { mkdirSync, utimesSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it, vi } from 'vitest';
import {
  ageTree,
  useProjectFixtures,
} from '../../core/diff/git/test-support/projects/project-fixtures.mts';
import { projectFilePaths, projectFilesUnderEach } from './project-files.mts';
import { cachedTree } from './listing-cache.mts';
import { withFrozenListings } from './scope/frozen-checks.mts';
import type { ListedEntry, TreeListing } from './project-files-types.mts';

const { gitProject, temporaryRoot } = useProjectFixtures();

const ORIGINAL_TIME = 1_600_000_000.5;
const FIRST_CHANGE = 1_600_000_100.5;
const SECOND_CHANGE = 1_600_000_200.5;
const FOLDER = 'a';
const NEW_FILE = 'a/new.txt';

function agedTop(): string {
  const top = temporaryRoot();
  mkdirSync(path.join(top, FOLDER));
  for (const folder of [FOLDER, '']) {
    utimesSync(path.join(top, folder), ORIGINAL_TIME, ORIGINAL_TIME);
  }
  return top;
}

function changeFolder(top: string, time: number): void {
  writeFileSync(path.join(top, FOLDER, `${String(time)}.txt`), '');
  utimesSync(path.join(top, FOLDER), time, time);
}

function sourcesOf(listed: TreeListing | undefined) {
  return {
    load: vi.fn(() => listed),
    relist: vi.fn((): ListedEntry[] => [{ file: NEW_FILE, kind: 'file' }]),
  };
}

const LISTING: TreeListing = {
  files: ['a/f.txt'],
  links: new Set<string>(),
  submodules: new Set<string>(),
  gitPaths: [],
};

it('leaves a change in one folder alone when another folder is asked about', () => {
  const top = agedTop();
  const sources = sourcesOf(LISTING);
  cachedTree(top, sources);
  changeFolder(top, FIRST_CHANGE);

  expect(cachedTree(top, sources, 'b')?.files).toEqual(LISTING.files);
  expect(sources.relist).not.toHaveBeenCalled();
  expect(cachedTree(top, sources, FOLDER)?.files).toEqual([NEW_FILE]);
});

describe('a frozen listing', () => {
  it('checks the listing at the first lookup, so a change made before the freeze is listed', () => {
    const top = agedTop();
    const sources = sourcesOf(LISTING);
    cachedTree(top, sources);
    changeFolder(top, FIRST_CHANGE);

    const tree = withFrozenListings(() => cachedTree(top, sources));

    expect(tree?.files).toEqual([NEW_FILE]);
    expect(sources.relist).toHaveBeenCalledTimes(1);
  });

  it('reuses the first listing for every later lookup until the freeze ends', () => {
    const top = agedTop();
    const sources = sourcesOf(LISTING);

    const [first, later] = withFrozenListings(() => {
      const found = cachedTree(top, sources);
      changeFolder(top, FIRST_CHANGE);
      return [found, cachedTree(top, sources)];
    });
    const relistsWhileFrozen = sources.relist.mock.calls.length;
    const thawed = cachedTree(top, sources);

    expect(later).toBe(first);
    expect(relistsWhileFrozen).toBe(0);
    expect(thawed?.files).toEqual([NEW_FILE]);
  });

  it('equals a fresh listing at its end when nothing changed during the freeze', () => {
    const top = agedTop();
    const sources = sourcesOf(LISTING);

    const frozen = withFrozenListings(() => cachedTree(top, sources));

    expect(cachedTree(top, sources)).toEqual(frozen);
  });

  it('stays frozen when a freeze inside it ends', () => {
    const top = agedTop();
    const sources = sourcesOf(LISTING);

    const files = withFrozenListings(() => {
      withFrozenListings(() => cachedTree(top, sources));
      changeFolder(top, SECOND_CHANGE);
      return cachedTree(top, sources)?.files;
    });

    expect(files).toEqual(LISTING.files);
    expect(sources.relist).not.toHaveBeenCalled();
  });

  it('lists the tree again after a first lookup that found none, then keeps what it found', () => {
    const top = agedTop();
    const sources = sourcesOf(undefined);
    sources.load.mockReturnValueOnce(undefined).mockReturnValue(LISTING);

    const trees = withFrozenListings(() => [
      cachedTree(top, sources),
      cachedTree(top, sources),
      cachedTree(top, sources),
    ]);

    expect(trees.map((tree) => tree?.files)).toEqual([undefined, LISTING.files, LISTING.files]);
    expect(sources.load).toHaveBeenCalledTimes(2);
  });
});

describe('a frozen listing asked about one folder at a time', () => {
  function agedProject() {
    const top = gitProject({ 'a/x/f.ts': '', 'b/h.ts': '' });
    ageTree(top);
    const [a, b, inner] = ['a', 'b', 'a/x'].map((folder) => path.join(top, ...folder.split('/')));
    return { top, a: String(a), b: String(b), inner: String(inner) };
  }

  it('checks each folder at its own first lookup, however wide the repository is', () => {
    const { a, b } = agedProject();

    const files = withFrozenListings(() => {
      projectFilePaths(a);
      writeFileSync(path.join(b, 'new.ts'), '');
      return projectFilePaths(b);
    });

    expect(files).toEqual(['h.ts', 'new.ts']);
  });

  it('keeps what it said about a folder when another folder makes it list everything again', () => {
    const { top, a, b, inner } = agedProject();

    const [first, later, inside] = withFrozenListings(() => {
      const found = projectFilePaths(a);
      writeFileSync(path.join(inner, 'new.ts'), '');
      writeFileSync(path.join(top, 'root.ts'), '');
      projectFilePaths(b);
      return [found, projectFilePaths(a), projectFilePaths(inner)];
    });

    expect(later).toEqual(first);
    expect(inside).toEqual(['f.ts']);
    expect(projectFilePaths(a)).toEqual(['x/f.ts', 'x/new.ts']);
  });

  it('holds for all roots of one batch', () => {
    const { a } = agedProject();

    const files = projectFilesUnderEach([a, a], {
      keepFile: () => {
        writeFileSync(path.join(a, 'new.ts'), '');
        return true;
      },
    });

    expect(files).toEqual([path.join(a, 'x', 'f.ts'), path.join(a, 'x', 'f.ts')]);
  });
});
