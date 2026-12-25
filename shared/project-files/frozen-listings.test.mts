import { mkdirSync, utimesSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it, vi } from 'vitest';
import { useProjectFixtures } from '../../core/diff/git/test-support/projects/project-fixtures.mts';
import { cachedTree } from './listing-cache.mts';
import { withFrozenListings } from './scope/frozen-checks.mts';
import type { ListedEntry, TreeListing } from './project-files-types.mts';

const { temporaryRoot } = useProjectFixtures();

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
