import { mkdirSync, readdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  ageTree,
  useProjectFixtures,
} from '../../../core/diff/git/test-support/projects/project-fixtures.mts';
import { currentListing } from '../listing-cache.mts';
import { projectFilePaths } from '../project-files.mts';
import { ignoredFolders, listFolders, loadTree } from '../repository-listing.mts';
import { listingStoreIn, STORED_LISTINGS_VARIABLE } from './stored-listings.mts';

const { temporaryRoot, gitProject } = useProjectFixtures();

const SOURCES = { ignored: ignoredFolders, load: loadTree, relist: listFolders };

function checkout(): string {
  const root = gitProject(
    { 'src/a.ts': '', 'logs/run.log': '', 'build/out/b.js': '' },
    { ignored: ['*.log', 'build/'] },
  );
  mkdirSync(path.join(root, 'empty', 'inner'), { recursive: true });
  ageTree(root);
  return root;
}

function listedBy(top: string, directory: string, load = vi.fn(loadTree)) {
  const tree = currentListing(top, {
    previous: undefined,
    sources: { ...SOURCES, load },
    store: listingStoreIn(directory),
  })?.tree;
  return { files: tree?.files, loads: load.mock.calls.length };
}

afterEach(() => {
  vi.unstubAllEnvs();
});

describe('the folders git reports as ignored', () => {
  it('names a folder an ignore rule matches, not a folder whose files are all ignored', () => {
    expect(ignoredFolders(checkout())).toEqual(['build']);
  });

  it('names the ignored folders below one folder', () => {
    const root = checkout();
    mkdirSync(path.join(root, 'src', 'build'));
    writeFileSync(path.join(root, 'src', 'build', 'c.js'), '');

    expect(ignoredFolders(root, ['src'])).toEqual(['src/build']);
  });
});

describe('one checkout listed by the processes of a run', () => {
  it.each([['empty/inner/new.ts'], ['empty/new.ts'], ['logs/new.ts'], ['src/new.ts']])(
    'shows a later process the file %s that appeared after the first one listed',
    (created) => {
      const top = checkout();
      const directory = temporaryRoot();
      listedBy(top, directory);
      writeFileSync(path.join(top, ...created.split('/')), '');

      const { files, loads } = listedBy(top, directory);

      expect(files).toEqual([created, 'src/a.ts'].toSorted());
      expect(loads).toBe(0);
    },
  );

  it('shows a later process the file in a folder that appeared after the first one listed', () => {
    const top = checkout();
    const directory = temporaryRoot();
    listedBy(top, directory);
    mkdirSync(path.join(top, 'src', 'late', 'deep'), { recursive: true });
    listedBy(top, directory);
    ageTree(top);
    listedBy(top, directory);
    writeFileSync(path.join(top, 'src', 'late', 'deep', 'new.ts'), '');

    expect(listedBy(top, directory).files).toEqual(['src/a.ts', 'src/late/deep/new.ts']);
  });

  it('keeps a file out that appears below an ignored folder', () => {
    const top = checkout();
    const directory = temporaryRoot();
    listedBy(top, directory);
    writeFileSync(path.join(top, 'build', 'out', 'new.js'), '');

    expect(listedBy(top, directory)).toEqual({ files: ['src/a.ts'], loads: 0 });
  });

  it('stores the listing in the folder the run names', () => {
    const top = checkout();
    const directory = temporaryRoot();
    vi.stubEnv(STORED_LISTINGS_VARIABLE, directory);

    expect(projectFilePaths(top)).toEqual(['src/a.ts']);
    expect(listingStoreIn(directory).read(top)?.tree.files).toEqual(['src/a.ts']);
    expect(readdirSync(directory)).toHaveLength(1);
  });
});
