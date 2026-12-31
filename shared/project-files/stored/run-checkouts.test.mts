import {
  mkdirSync,
  readdirSync,
  readFileSync,
  symlinkSync,
  utimesSync,
  writeFileSync,
} from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  ageTree,
  useProjectFixtures,
} from '../../../core/diff/git/test-support/projects/project-fixtures.mts';
import { byText } from '../../text-order/by-text.mts';
import { currentListing } from '../listing-cache.mts';
import { listCheckoutForRun, projectFilePaths } from '../project-files.mts';
import { ignoredEntries, ignoredFolders, listFolders, loadTree } from '../repository-listing.mts';
import { listingStoreIn, STORED_LISTINGS_VARIABLE } from './stored-listings.mts';

const { temporaryRoot, gitProject } = useProjectFixtures();

const SOURCES = { ignored: ignoredFolders, ignoredEntries, load: loadTree, relist: listFolders };
const SIBLINGS = 70;
const CHANGED_TIME = 1_700_000_000.5;

function indexes(): number[] {
  return Array.from({ length: SIBLINGS }, (_, index) => index);
}

function listedBy(top: string, directory: string) {
  const load = vi.fn(loadTree);
  const relist = vi.fn(listFolders);
  const tree = currentListing(top, {
    previous: undefined,
    sources: { ...SOURCES, load, relist },
    store: listingStoreIn(directory),
  })?.tree;
  return { files: tree?.files, loads: load.mock.calls.length, relists: relist.mock.calls };
}

afterEach(() => {
  vi.unstubAllEnvs();
});

describe('a checkout the run made and listed once', () => {
  it('stores nothing for a folder that is not a repository', () => {
    const directory = temporaryRoot();
    vi.stubEnv(STORED_LISTINGS_VARIABLE, directory);

    listCheckoutForRun(temporaryRoot());

    expect(readdirSync(directory)).toEqual([]);
  });

  it.each([
    { name: 'holds what git tracks', tracked: ['src/a.ts', 'src/b.ts'], isAskedAll: false },
    { name: 'also holds a new file', tracked: ['src/a.ts'], isAskedAll: true },
  ])(
    'asks git which files are not tracked: $isAskedAll when it $name',
    ({ tracked, isAskedAll }) => {
      const top = gitProject({ 'src/a.ts': '', 'src/b.ts': '' }, { tracked });
      const trace = path.join(temporaryRoot(), 'git.txt');
      vi.stubEnv(STORED_LISTINGS_VARIABLE, temporaryRoot());
      vi.stubEnv('GIT_TRACE', trace);

      listCheckoutForRun(top);

      expect(readFileSync(trace, 'utf8').includes('--others')).toBe(isAskedAll);
      expect(projectFilePaths(top)).toEqual(['src/a.ts', 'src/b.ts']);
    },
  );

  it('is read by every later process of the run without listing the whole tree', () => {
    const top = gitProject({ 'src/a.ts': '' });
    ageTree(top);
    const directory = temporaryRoot();
    vi.stubEnv(STORED_LISTINGS_VARIABLE, directory);
    listCheckoutForRun(top);

    expect(listedBy(top, directory)).toEqual({ files: ['src/a.ts'], loads: 0, relists: [] });
  });

  it('still shows a later process a file that appeared after it was listed', () => {
    const top = gitProject({ 'src/a.ts': '' });
    ageTree(top);
    const directory = temporaryRoot();
    vi.stubEnv(STORED_LISTINGS_VARIABLE, directory);
    listCheckoutForRun(top);
    writeFileSync(path.join(top, 'src', 'b.ts'), '');

    const { files, loads, relists } = listedBy(top, directory);

    expect([files, loads, relists]).toEqual([['src/a.ts', 'src/b.ts'], 0, [[top, ['src']]]]);
  });

  it('does not list the whole tree again when only an ignored folder appears at its top', () => {
    const top = gitProject({ 'src/a.ts': '' }, { ignored: ['node_modules/'] });
    ageTree(top);
    const directory = temporaryRoot();
    vi.stubEnv(STORED_LISTINGS_VARIABLE, directory);
    listCheckoutForRun(top);
    mkdirSync(path.join(top, 'node_modules', 'pkg'), { recursive: true });
    writeFileSync(path.join(top, 'node_modules', 'pkg', 'index.js'), '');
    utimesSync(top, CHANGED_TIME, CHANGED_TIME);

    expect(listedBy(top, directory)).toEqual({
      files: ['src/a.ts'],
      loads: 0,
      relists: [],
    });
  });

  it.each([
    { rule: 'node_modules', listed: [] },
    { rule: 'node_modules/', listed: ['node_modules'] },
  ])('lists nothing again when a link appears at its top beside $rule', ({ rule, listed }) => {
    const top = gitProject({ 'src/a.ts': '' }, { ignored: [rule] });
    const installed = temporaryRoot();
    ageTree(top);
    const directory = temporaryRoot();
    vi.stubEnv(STORED_LISTINGS_VARIABLE, directory);
    listCheckoutForRun(top);
    symlinkSync(installed, path.join(top, 'node_modules'));
    writeFileSync(path.join(top, '.nitpicker-diff-lint.json'), '');
    utimesSync(top, CHANGED_TIME, CHANGED_TIME);

    expect(listedBy(top, directory)).toEqual({
      files: [...listed, 'src/a.ts'],
      loads: 0,
      relists: [],
    });
    expect(loadTree(top)?.files).toEqual([...listed, 'src/a.ts']);
  });

  it('lists the whole tree again when a file appears at its top', () => {
    const top = gitProject({ 'src/a.ts': '' }, { ignored: ['node_modules/'] });
    ageTree(top);
    const directory = temporaryRoot();
    vi.stubEnv(STORED_LISTINGS_VARIABLE, directory);
    listCheckoutForRun(top);
    writeFileSync(path.join(top, 'b.ts'), '');
    utimesSync(top, CHANGED_TIME, CHANGED_TIME);

    const { files, loads } = listedBy(top, directory);

    expect([files, loads]).toEqual([['b.ts', 'src/a.ts'], 1]);
  });

  it('keeps the listing in the process that made it', () => {
    const top = gitProject({ 'src/a.ts': '' });
    vi.stubEnv(STORED_LISTINGS_VARIABLE, temporaryRoot());
    listCheckoutForRun(top);

    expect(projectFilePaths(top)).toEqual(['src/a.ts']);
  });
});

describe('a process that keeps its own listing while others store newer ones', () => {
  function changedCheckout() {
    const top = gitProject({ 'src/a.ts': '', 'lib/c.ts': '' });
    ageTree(top);
    const store = listingStoreIn(temporaryRoot());
    const own = currentListing(top, { previous: undefined, sources: SOURCES, store });
    writeFileSync(path.join(top, 'src', 'b.ts'), '');
    utimesSync(path.join(top, 'src'), CHANGED_TIME, CHANGED_TIME);
    return { top, store, own };
  }

  function lookAgain({ top, store, own }: ReturnType<typeof changedCheckout>) {
    const load = vi.fn(loadTree);
    const relist = vi.fn(listFolders);
    const sources = { ...SOURCES, load, relist };
    const files = currentListing(top, { previous: own, sources, store })?.tree.files;
    return { files, loads: load.mock.calls.length, relists: relist.mock.calls };
  }

  it('takes the newer stored listing instead of listing the changed folder itself', () => {
    const checkout = changedCheckout();
    const { top, store } = checkout;
    const stored = currentListing(top, { previous: undefined, sources: SOURCES, store });

    expect(stored?.tree.files).toEqual(['lib/c.ts', 'src/a.ts', 'src/b.ts']);
    expect(lookAgain(checkout)).toEqual({ files: stored?.tree.files, loads: 0, relists: [] });
  });

  it('lists only what changed since the newer stored listing', () => {
    const checkout = changedCheckout();
    const { top, store } = checkout;
    currentListing(top, { previous: undefined, sources: SOURCES, store });
    writeFileSync(path.join(top, 'lib', 'd.ts'), '');
    utimesSync(path.join(top, 'lib'), CHANGED_TIME, CHANGED_TIME);

    expect(lookAgain(checkout)).toEqual({
      files: ['lib/c.ts', 'lib/d.ts', 'src/a.ts', 'src/b.ts'],
      loads: 0,
      relists: [[top, ['lib']]],
    });
  });

  it('sees a change in a folder only the newer stored listing knows', () => {
    const checkout = changedCheckout();
    const { top, store } = checkout;
    const added = path.join(top, 'src', 'added');
    mkdirSync(added);
    writeFileSync(path.join(added, 'e.ts'), '');
    utimesSync(added, CHANGED_TIME, CHANGED_TIME);
    utimesSync(path.dirname(added), CHANGED_TIME, CHANGED_TIME);
    currentListing(top, { previous: undefined, sources: SOURCES, store });
    writeFileSync(path.join(added, 'f.ts'), '');
    utimesSync(added, CHANGED_TIME + 1, CHANGED_TIME + 1);

    expect(lookAgain(checkout)).toEqual({
      files: ['lib/c.ts', 'src/a.ts', 'src/added/e.ts', 'src/added/f.ts', 'src/b.ts'],
      loads: 0,
      relists: [[top, ['src/added']]],
    });
  });

  it('keeps its own listing when the stored one is older', () => {
    const checkout = changedCheckout();
    const { top, store, own } = checkout;
    const quiet = { read: store.read, write: () => undefined };
    const newer = currentListing(top, { previous: own, sources: SOURCES, store: quiet });
    writeFileSync(path.join(top, 'lib', 'd.ts'), '');
    utimesSync(path.join(top, 'lib'), CHANGED_TIME, CHANGED_TIME);

    expect(lookAgain({ top, store, own: newer })).toEqual({
      files: ['lib/c.ts', 'lib/d.ts', 'src/a.ts', 'src/b.ts'],
      loads: 0,
      relists: [[top, ['lib']]],
    });
  });

  it('does not read the store while its own listing is current', () => {
    const { top, store } = changedCheckout();
    const own = currentListing(top, { previous: undefined, sources: SOURCES, store });
    const read = vi.fn(store.read);

    currentListing(top, { previous: own, sources: SOURCES, store: { read, write: store.write } });

    expect(read).not.toHaveBeenCalled();
  });
});

describe('a checkout where many folders changed after it was listed', () => {
  function reportsCheckout(): string {
    const files = Object.fromEntries(
      Array.from({ length: SIBLINGS }, (_, index) => [`reports/p${String(index)}/old.json`, '']),
    );
    const top = gitProject({ 'src/a.ts': '', ...files });
    ageTree(top);
    return top;
  }

  it('lists their common folder again instead of the whole repository', () => {
    const top = reportsCheckout();
    const directory = temporaryRoot();
    listedBy(top, directory);
    for (const index of indexes()) {
      const folder = path.join(top, 'reports', `p${String(index)}`);
      writeFileSync(path.join(folder, 'new.json'), '');
      utimesSync(folder, CHANGED_TIME, CHANGED_TIME);
    }

    const { files, loads, relists } = listedBy(top, directory);

    const reports = indexes().flatMap((index) =>
      ['new', 'old'].map((name) => `reports/p${String(index)}/${name}.json`),
    );
    expect(files).toEqual([...reports, 'src/a.ts'].toSorted(byText));
    expect([loads, relists]).toEqual([0, [[top, ['reports']]]]);
  });

  it('lists the whole repository again when the changed folders only meet at its top', () => {
    const files = Object.fromEntries(
      Array.from({ length: SIBLINGS }, (_, index) => [`top${String(index)}/inner/old.json`, '']),
    );
    const top = gitProject({ 'src/a.ts': '', ...files });
    ageTree(top);
    const directory = temporaryRoot();
    listedBy(top, directory);
    for (const index of indexes()) {
      const folder = path.join(top, `top${String(index)}`, 'inner');
      writeFileSync(path.join(folder, 'new.json'), '');
      utimesSync(folder, CHANGED_TIME, CHANGED_TIME);
    }

    const { files: listed, loads, relists } = listedBy(top, directory);

    expect([loads, relists, listed]).toEqual([
      1,
      [],
      [
        'src/a.ts',
        ...indexes().flatMap((index) =>
          ['new', 'old'].map((name) => `top${String(index)}/inner/${name}.json`),
        ),
      ].toSorted(byText),
    ]);
  });
});
