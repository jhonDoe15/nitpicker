import { mkdirSync, rmSync, utimesSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it, vi } from 'vitest';
import {
  ageTree,
  useProjectFixtures,
} from '../../../core/diff/git/test-support/projects/project-fixtures.mts';
import { fixtureGit } from '../../../core/diff/git/test-support/git-repository.mts';
import { currentListing } from '../listing-cache.mts';
import { ignoredEntries, ignoredFolders, listFolders, loadTree } from '../repository-listing.mts';
import { listingStoreIn, type StampedListing } from '../stored/stored-listings.mts';

const { temporaryRoot, gitProject } = useProjectFixtures();

const CHANGED_TIME = 1_700_000_000.5;
const LATER_TIME = 1_700_000_100.5;

function checkout(ignoredHere: Readonly<Record<string, string>> = {}) {
  const top = gitProject({ ...ignoredHere, 'a/x/f.ts': '', 'a/y/g.ts': '', 'b/h.ts': '' });
  ageTree(top);
  const load = vi.fn(loadTree);
  const relist = vi.fn(listFolders);
  const kept = listingStoreIn(temporaryRoot());
  const store = { read: vi.fn(kept.read), write: vi.fn(kept.write) };
  const ignored = vi.fn(ignoredEntries);
  const sources = { load, relist, ignored: ignoredFolders, ignoredEntries: ignored };
  const first = currentListing(top, { previous: undefined, sources, store });
  load.mockClear();
  ignored.mockClear();
  store.read.mockClear();
  store.write.mockClear();
  function ask(previous: StampedListing | undefined, scope?: string) {
    return currentListing(top, {
      previous,
      sources,
      store,
      ...(scope === undefined ? {} : { scope }),
    });
  }
  function addFile(file: string, time = CHANGED_TIME): void {
    const absolute = path.join(top, ...file.split('/'));
    writeFileSync(absolute, '');
    utimesSync(path.dirname(absolute), time, time);
  }
  return { top, first, ask, addFile, load, relist, ignored, store };
}

describe('a listing asked about one folder', () => {
  it('leaves a change in another folder for whoever asks about that folder', () => {
    const { first, ask, addFile, relist } = checkout();
    addFile('b/new.ts');

    const about = ask(first, 'a');

    expect(about).toBe(first);
    expect(relist).not.toHaveBeenCalled();
    expect(ask(about, 'b')?.tree.files).toEqual(['a/x/f.ts', 'a/y/g.ts', 'b/h.ts', 'b/new.ts']);
    expect(relist.mock.calls.map(([, folders]) => folders)).toEqual([['b']]);
  });

  it('still finds the change elsewhere after its own folder was listed again', () => {
    const { first, ask, addFile } = checkout();
    addFile('b/new.ts');
    addFile('a/x/new.ts');

    const about = ask(first, 'a/x');

    expect(about?.tree.files).toEqual(['a/x/f.ts', 'a/x/new.ts', 'a/y/g.ts', 'b/h.ts']);
    expect(ask(about)?.tree.files).toEqual([
      'a/x/f.ts',
      'a/x/new.ts',
      'a/y/g.ts',
      'b/h.ts',
      'b/new.ts',
    ]);
  });

  it('sees an ignore file that appears above the folder', () => {
    const { top, first, ask } = checkout();
    writeFileSync(path.join(top, 'a', '.gitignore'), 'f.ts\nnew.ts\n');
    writeFileSync(path.join(top, 'a', 'x', 'new.ts'), '');

    expect(ask(first, 'a/x')?.tree.files).toEqual(['a/.gitignore', 'a/y/g.ts', 'b/h.ts']);
  });

  it('sees that the folder above it was replaced', () => {
    const { top, first, ask, addFile } = checkout();
    rmSync(path.join(top, 'a'), { recursive: true });
    mkdirSync(path.join(top, 'a', 'x'), { recursive: true });
    addFile('a/x/other.ts');

    expect(ask(first, 'a/x')?.tree.files).toEqual(['a/x/other.ts', 'b/h.ts']);
  });
});

describe('the files of git and the ignore files', () => {
  it('lists a folder again when the index gained an ignored file of it', () => {
    const { top, first, ask } = checkout({ '.gitignore': 'g.ts\n' });
    fixtureGit(top, ['add', '--force', 'a/y/g.ts']);

    expect(first?.tree.files).toEqual(['.gitignore', 'a/x/f.ts', 'b/h.ts']);
    expect(ask(first, 'a')?.tree.files).toEqual(['.gitignore', 'a/x/f.ts', 'a/y/g.ts', 'b/h.ts']);
  });

  it('leaves the ignore file of another folder for whoever asks about that folder', () => {
    const { top, first, ask, load } = checkout({ 'b/.gitignore': 'none.ts\n' });
    writeFileSync(path.join(top, 'b', '.gitignore'), 'h.ts\n');

    expect(ask(first, 'a')).toBe(first);
    expect(load).not.toHaveBeenCalled();
    expect(ask(first, 'b')?.tree.files).toEqual(['a/x/f.ts', 'a/y/g.ts', 'b/.gitignore']);
  });

  it('are asked once for all processes about an ignored folder that appears in the root', () => {
    const { first, ask, top, ignored, load } = checkout({ '.gitignore': 'installed/\n' });
    mkdirSync(path.join(top, 'installed'));
    utimesSync(top, CHANGED_TIME, CHANGED_TIME);

    ask(undefined, 'a');
    const asked = ignored.mock.calls.length;

    expect(asked).toBeGreaterThan(0);
    expect(load).not.toHaveBeenCalled();
    expect(ask(undefined, 'b')?.tree.files).toEqual(first?.tree.files);
    expect(ignored).toHaveBeenCalledTimes(asked);
  });
});

describe('a folder whose time moved while its entries stayed', () => {
  function touchedCheckout() {
    const made = checkout();
    made.addFile('b/temporary.ts');
    rmSync(path.join(made.top, 'b', 'temporary.ts'));
    utimesSync(path.join(made.top, 'b'), CHANGED_TIME, CHANGED_TIME);
    return made;
  }

  it('is neither listed, read from the store nor stored again', () => {
    const { first, ask, relist, store } = touchedCheckout();

    const current = ask(first, 'b');

    expect(current?.tree).toBe(first?.tree);
    expect([relist, store.read, store.write].map((mock) => mock.mock.calls.length)).toEqual([
      0, 0, 0,
    ]);
    expect(ask(current, 'b')).toBe(current);
  });

  it('is still recognised after another folder was listed again', () => {
    const { first, ask, addFile, relist } = touchedCheckout();
    addFile('a/x/new.ts');

    ask(ask(first, 'a/x'), 'b');

    expect(relist.mock.calls.map(([, folders]) => folders)).toEqual([['a/x']]);
  });

  it('is listed once a file does appear in it', () => {
    const { first, ask, addFile } = touchedCheckout();
    const current = ask(first, 'b');
    addFile('b/new.ts', LATER_TIME);

    expect(ask(current, 'b')?.tree.files).toEqual(['a/x/f.ts', 'a/y/g.ts', 'b/h.ts', 'b/new.ts']);
  });

  it('does not make its process prefer its own listing to one stored later', () => {
    const { first, ask, addFile, relist } = touchedCheckout();
    const current = ask(first, 'b');
    addFile('a/x/new.ts');
    ask(first, 'a');
    relist.mockClear();

    expect(ask(current, 'a')?.tree.files).toEqual(['a/x/f.ts', 'a/x/new.ts', 'a/y/g.ts', 'b/h.ts']);
    expect(relist).not.toHaveBeenCalled();
  });
});
