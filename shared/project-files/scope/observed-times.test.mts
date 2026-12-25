import { mkdirSync, utimesSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useProjectFixtures } from '../../../core/diff/git/test-support/projects/project-fixtures.mts';
import type { StampedListing } from '../stored/stored-listings.mts';
import { changedIndexes, observedNow, retimed, withoutFolders } from './observed-times.mts';
import { isWithinAny, scopedIndexes } from './scoped-paths.mts';

const { temporaryRoot } = useProjectFixtures();

const OLD_SECONDS = 1_600_000_000.5;
const OLD_TIME = OLD_SECONDS * 1000;

function entryOf(top: string, stampedAt: number): StampedListing {
  for (const folder of ['a', 'b']) {
    mkdirSync(path.join(top, folder), { recursive: true });
    utimesSync(path.join(top, folder), OLD_SECONDS, OLD_SECONDS);
  }
  return {
    tree: { files: [], links: new Set(), submodules: new Set(), gitPaths: [] },
    folders: ['a', 'b'],
    digests: ['one', 'two'],
    rootFolders: [],
    paths: ['a', 'b'].map((folder) => path.join(top, folder)),
    places: ['a', 'b'],
    times: [OLD_TIME, OLD_TIME],
    stampedAt,
    listedAt: stampedAt,
  };
}

describe('the times seen for one folder', () => {
  it('keeps checking a folder nobody looked at whose stamped time could hide a change', () => {
    const entry = entryOf(temporaryRoot(), OLD_TIME + 1);

    const later = retimed(entry, observedNow(entry, 'a'));

    expect([...changedIndexes(later, observedNow(later, '.'))]).toEqual([1]);
  });

  it('settles every folder once all were looked at', () => {
    const entry = entryOf(temporaryRoot(), OLD_TIME + 1);

    const later = retimed(entry, observedNow(entry, '.'));

    expect(changedIndexes(later, observedNow(later, '.')).size).toBe(0);
  });

  it('drops the stamps of folders that are listed again', () => {
    const entry = entryOf(temporaryRoot(), OLD_TIME + 1);

    expect(withoutFolders(entry, ['a'])).toEqual({
      folders: ['b'],
      digests: ['two'],
      paths: [entry.paths[1]],
      times: [OLD_TIME],
    });
  });
});

describe('the places that concern a folder', () => {
  const PLACES = ['.', 'a', 'a/x', 'a/x/deep', 'a/xy', 'b'];

  it.each([
    ['.', [0, 1, 2, 3, 4, 5]],
    ['a/x', [0, 1, 2, 3]],
    ['b', [0, 5]],
    ['a/x/deep/ignored', [0, 1, 2, 3]],
  ])('for %j are what is above, at and below it', (scope, indexes) => {
    expect(scopedIndexes(PLACES, scope)).toEqual(indexes);
  });

  it('tells a folder from another one whose name starts the same', () => {
    expect(isWithinAny('a/xy', ['a/x'])).toBe(false);
    expect(isWithinAny('a/x/deep', ['b', 'a/x'])).toBe(true);
  });
});
