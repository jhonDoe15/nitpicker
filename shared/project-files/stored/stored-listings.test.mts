import {
  mkdirSync,
  readdirSync,
  readFileSync,
  renameSync,
  rmSync,
  utimesSync,
  writeFileSync,
} from 'node:fs';
import path from 'node:path';
import { describe, expect, it, vi } from 'vitest';
import { useProjectFixtures } from '../../../core/diff/git/test-support/projects/project-fixtures.mts';
import { currentListing } from '../listing-cache.mts';
import type { ListedEntry, TreeListing } from '../project-files-types.mts';
import { listingStoreIn, STORED_LISTINGS_OFF, type StampedListing } from './stored-listings.mts';

const { temporaryRoot } = useProjectFixtures();

const ORIGINAL_TIME = 1_600_000_000.5;
const CHANGED_TIME = 1_600_000_100.5;

function agedTop(): string {
  const top = temporaryRoot();
  for (const folder of ['a', 'b']) {
    mkdirSync(path.join(top, folder));
  }
  for (const folder of ['a', 'b', '']) {
    utimesSync(path.join(top, folder), ORIGINAL_TIME, ORIGINAL_TIME);
  }
  return top;
}

function changeFolder(folder: string): void {
  writeFileSync(path.join(folder, 'new.txt'), '');
  utimesSync(folder, CHANGED_TIME, CHANGED_TIME);
}

function listing(files: string[] = ['a/f.txt', 'b/g.txt']): TreeListing {
  return { files, links: new Set(['b/g.txt']), submodules: new Set<string>(), gitPaths: [] };
}

function stampedListing(top: string): StampedListing {
  return {
    tree: listing(),
    folders: ['.', 'a', 'b'],
    digests: ['', '', ''],
    rootFolders: ['d1:a', 'd2:b'],
    paths: [top, path.join(top, 'a'), path.join(top, 'b')],
    places: ['.', 'a', 'b'],
    times: [1, 2, 3],
    stampedAt: 4,
    listedAt: 4,
  };
}

describe('the listing store of a run', () => {
  it('gives back the listing one process stored for a repository', () => {
    const top = agedTop();
    const directory = temporaryRoot();
    listingStoreIn(directory).write(top, stampedListing(top));

    expect(listingStoreIn(directory).read(top)).toEqual(stampedListing(top));
  });

  it('has no listing for a repository nobody stored', () => {
    const directory = temporaryRoot();
    listingStoreIn(directory).write('/one', stampedListing('/one'));

    expect(listingStoreIn(directory).read('/other')).toBeUndefined();
  });

  it.each([['{'], ['{"format":1}'], ['[]']])('ignores the unreadable store file %j', (text) => {
    const top = agedTop();
    const directory = temporaryRoot();
    listingStoreIn(directory).write(top, stampedListing(top));
    const [file = ''] = readdirSync(directory);
    writeFileSync(path.join(directory, file), text);

    expect(listingStoreIn(directory).read(top)).toBeUndefined();
  });

  it('ignores a store file whose lists are not all lists of text', () => {
    const top = agedTop();
    const directory = temporaryRoot();
    listingStoreIn(directory).write(top, stampedListing(top));
    const [file = ''] = readdirSync(directory);
    const stored = path.join(directory, file);
    const record: unknown = JSON.parse(readFileSync(stored, 'utf8'));
    writeFileSync(stored, JSON.stringify({ ...Object(record), links: [1] }));

    expect(listingStoreIn(directory).read(top)).toBeUndefined();
  });

  it('ignores a store file whose times do not match its paths', () => {
    const top = agedTop();
    const directory = temporaryRoot();
    listingStoreIn(directory).write(top, { ...stampedListing(top), times: [1] });

    expect(listingStoreIn(directory).read(top)).toBeUndefined();
  });

  it.each([[undefined], [''], [STORED_LISTINGS_OFF], [path.join('/nonexistent', 'listings')]])(
    'stores nothing and fails nothing with the directory %j',
    (directory) => {
      const store = listingStoreIn(directory);
      store.write('/one', stampedListing('/one'));

      expect(store.read('/one')).toBeUndefined();
    },
  );

  it('leaves no partial file behind', () => {
    const top = agedTop();
    const directory = temporaryRoot();
    listingStoreIn(directory).write(top, stampedListing(top));
    listingStoreIn(directory).write(top, stampedListing(top));

    expect(readdirSync(directory)).toHaveLength(1);
  });
});

describe('a listing shared by the processes of a run', () => {
  function sources(tree: TreeListing, relisted: ListedEntry[] = []) {
    return { load: vi.fn(() => tree), relist: vi.fn(() => relisted) };
  }

  it('lists the tree once for every process of the run', () => {
    const top = agedTop();
    const store = listingStoreIn(temporaryRoot());
    const first = sources(listing());
    const second = sources(listing(['never listed']));
    currentListing(top, { previous: undefined, sources: first, store });

    const tree = currentListing(top, { previous: undefined, sources: second, store })?.tree;

    expect(tree).toEqual(listing());
    expect(first.load).toHaveBeenCalledTimes(1);
    expect(second.load).not.toHaveBeenCalled();
    expect(second.relist).not.toHaveBeenCalled();
  });

  it('lists only the folder that changed after another process stored the tree', () => {
    const top = agedTop();
    const store = listingStoreIn(temporaryRoot());
    currentListing(top, { previous: undefined, sources: sources(listing()), store });
    changeFolder(path.join(top, 'a'));
    const second = sources(listing(), [{ file: 'a/new.txt', kind: 'file' }]);

    const tree = currentListing(top, { previous: undefined, sources: second, store })?.tree;

    expect(tree?.files).toEqual(['a/new.txt', 'b/g.txt']);
    expect(second.load).not.toHaveBeenCalled();
    expect(second.relist.mock.calls).toEqual([[top, ['a']]]);
  });

  it('stores the patched tree for the processes that come later', () => {
    const top = agedTop();
    const store = listingStoreIn(temporaryRoot());
    currentListing(top, { previous: undefined, sources: sources(listing()), store });
    changeFolder(path.join(top, 'a'));
    currentListing(top, {
      previous: undefined,
      sources: sources(listing(), [{ file: 'a/new.txt', kind: 'file' }]),
      store: store,
    });
    const third = sources(listing());

    const tree = currentListing(top, { previous: undefined, sources: third, store })?.tree;

    expect(tree?.files).toEqual(['a/new.txt', 'b/g.txt']);
    expect(third.load).not.toHaveBeenCalled();
    expect(third.relist).not.toHaveBeenCalled();
  });

  it('lists a folder again when it changed while the tree was being listed', () => {
    const top = agedTop();
    const store = listingStoreIn(temporaryRoot());
    const started = 1_700_000_000_123;
    const during = (started + 10) / 1000;
    const clock = vi
      .spyOn(Date, 'now')
      .mockReturnValueOnce(started)
      .mockReturnValue(started + 5000);
    const first = {
      load: vi.fn(() => {
        utimesSync(path.join(top, 'a'), during, during);
        return listing();
      }),
      relist: vi.fn(() => []),
    };
    currentListing(top, { previous: undefined, sources: first, store });
    clock.mockRestore();
    const second = sources(listing(), [{ file: 'a/late.txt', kind: 'file' }]);

    const tree = currentListing(top, { previous: undefined, sources: second, store })?.tree;

    expect(tree?.files).toEqual(['a/late.txt', 'b/g.txt']);
    expect(second.relist.mock.calls).toEqual([[top, ['a']]]);
  });

  it('lists the whole tree again when the root folder changed', () => {
    const top = agedTop();
    const store = listingStoreIn(temporaryRoot());
    currentListing(top, { previous: undefined, sources: sources(listing()), store });
    changeFolder(top);
    const second = sources(listing(['a/f.txt']));

    const tree = currentListing(top, { previous: undefined, sources: second, store })?.tree;

    expect(tree?.files).toEqual(['a/f.txt']);
    expect(second.load).toHaveBeenCalledTimes(1);
  });

  it('does not walk a changed folder that is itself ignored', () => {
    const top = agedTop();
    mkdirSync(path.join(top, 'a', 'deep'));
    utimesSync(path.join(top, 'a'), ORIGINAL_TIME, ORIGINAL_TIME);
    const store = listingStoreIn(temporaryRoot());
    const ignored = vi.fn((_top: string, folders?: readonly string[]) =>
      folders?.includes('a') === true ? ['a'] : [],
    );
    const withIgnored = (tree: TreeListing, relisted: ListedEntry[] = []) => ({
      ...sources(tree, relisted),
      ignored,
    });
    currentListing(top, { previous: undefined, sources: withIgnored(listing()), store });
    changeFolder(path.join(top, 'a'));

    const current = currentListing(top, {
      previous: undefined,
      sources: withIgnored(listing(), [{ file: 'a/new.txt', kind: 'file' }]),
      store,
    });

    expect([current?.tree.files, current?.folders.toSorted(), ignored.mock.calls.at(-1)]).toEqual([
      ['a/new.txt', 'b/g.txt'],
      ['.', 'a', 'b'],
      [top, ['a']],
    ]);
  });

  it('lists several changed folders with one request for all of them', () => {
    const top = agedTop();
    const store = listingStoreIn(temporaryRoot());
    const ignored = vi.fn((_top: string, _folders?: readonly string[]): string[] => []);
    const first = { ...sources(listing()), ignored };
    currentListing(top, { previous: undefined, sources: first, store });
    changeFolder(path.join(top, 'a'));
    changeFolder(path.join(top, 'b'));
    ignored.mockClear();
    const second = { ...sources(listing()), ignored };

    currentListing(top, { previous: undefined, sources: second, store });

    expect([second.relist.mock.calls, ignored.mock.calls]).toEqual([
      [[top, ['a', 'b']]],
      [[top, ['a', 'b']]],
    ]);
  });

  it('lists nothing again when a file was added to a folder and removed before the next look', () => {
    const top = agedTop();
    const store = listingStoreIn(temporaryRoot());
    currentListing(top, { previous: undefined, sources: sources(listing()), store });
    writeFileSync(path.join(top, 'a', 'passing.json'), '');
    rmSync(path.join(top, 'a', 'passing.json'));
    utimesSync(path.join(top, 'a'), CHANGED_TIME, CHANGED_TIME);
    const second = sources(listing(['never listed']));

    const tree = currentListing(top, { previous: undefined, sources: second, store })?.tree;
    const third = sources(listing(['never listed']));
    currentListing(top, { previous: undefined, sources: third, store });

    expect(tree).toEqual(listing());
    expect(
      [second.load, second.relist, third.load, third.relist].map(({ mock }) => mock.calls),
    ).toEqual([[], [], [], []]);
  });

  it("lists nothing again for the run's own files in a folder", () => {
    const top = agedTop();
    const store = listingStoreIn(temporaryRoot());
    currentListing(top, { previous: undefined, sources: sources(listing()), store });
    writeFileSync(path.join(top, 'a', '.nitpicker-diff-typecheck.json'), '');
    utimesSync(path.join(top, 'a'), CHANGED_TIME, CHANGED_TIME);
    const second = sources(listing(['never listed']));

    const tree = currentListing(top, { previous: undefined, sources: second, store })?.tree;

    expect(tree).toEqual(listing());
    expect(second.relist).not.toHaveBeenCalled();
  });

  it('lists a folder again when an entry kept its name but became a folder', () => {
    const top = agedTop();
    writeFileSync(path.join(top, 'a', 'f.txt'), '');
    utimesSync(path.join(top, 'a'), ORIGINAL_TIME, ORIGINAL_TIME);
    const store = listingStoreIn(temporaryRoot());
    currentListing(top, { previous: undefined, sources: sources(listing()), store });
    rmSync(path.join(top, 'a', 'f.txt'));
    mkdirSync(path.join(top, 'a', 'f.txt'));
    utimesSync(path.join(top, 'a'), CHANGED_TIME, CHANGED_TIME);
    const second = sources(listing(), []);

    const tree = currentListing(top, { previous: undefined, sources: second, store })?.tree;

    expect(tree?.files).toEqual(['b/g.txt']);
    expect(second.relist.mock.calls).toEqual([[top, ['a']]]);
  });

  it('lists a repository again when two of its root folders swapped names', () => {
    const top = agedTop();
    mkdirSync(path.join(top, '.git'));
    utimesSync(top, ORIGINAL_TIME, ORIGINAL_TIME);
    const store = listingStoreIn(temporaryRoot());
    currentListing(top, { previous: undefined, sources: sources(listing()), store });
    renameSync(path.join(top, 'a'), path.join(top, 'swap'));
    renameSync(path.join(top, 'b'), path.join(top, 'a'));
    renameSync(path.join(top, 'swap'), path.join(top, 'b'));
    utimesSync(top, CHANGED_TIME, CHANGED_TIME);
    const second = sources(listing(['a/g.txt', 'b/f.txt']));

    const tree = currentListing(top, { previous: undefined, sources: second, store })?.tree;

    expect(tree?.files).toEqual(['a/g.txt', 'b/f.txt']);
    expect(second.load).toHaveBeenCalledTimes(1);
  });
});
