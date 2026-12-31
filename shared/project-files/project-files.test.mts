import { mkdirSync, rmSync, symlinkSync, utimesSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it, vi } from 'vitest';
import { fixtureGit } from '../../core/diff/git/test-support/git-repository.mts';
import { cachedTree } from './listing-cache.mts';
import type { ListedEntry, TreeListing } from './project-files-types.mts';
import { projectFilePaths, projectFilesUnder, projectFilesUnderEach } from './project-files.mts';
import {
  relativeTo,
  useProjectFixtures,
} from '../../core/diff/git/test-support/projects/project-fixtures.mts';

const { gitProject, outsideGit, temporaryRoot } = useProjectFixtures();

const SOURCES = { 'src/a.mjs': '', 'src/deep/b.mjs': '', 'README.md': '' };

function nestedClone(root: string, name: string): void {
  const clone = path.join(root, name);
  mkdirSync(clone);
  fixtureGit(clone, ['init', '-q']);
  writeFileSync(path.join(clone, 'e.mjs'), '');
}

describe('projectFilePaths in a Git checkout', () => {
  it('lists tracked and untracked files except ignored ones, nested checkouts and gitlinks', () => {
    const root = gitProject(
      {
        ...SOURCES,
        '.scratch/tsconfig.json': '{}',
        'worktree/.git': 'gitdir: /nonexistent\n',
        'worktree/src/c.mjs': '',
        'worktree/src/deep/d.mjs': '',
      },
      { ignored: ['.scratch/'], tracked: ['src/a.mjs'] },
    );
    nestedClone(root, 'clone');

    expect(projectFilePaths(root)).toEqual(['README.md', 'src/a.mjs', 'src/deep/b.mjs']);
  });

  it("leaves the run's own temporary files out of the listing", () => {
    const root = gitProject({
      ...SOURCES,
      'src/.nitpicker-diff-typecheck.json': '{}',
      '.nitpicker-diff-knip/config.json': '{}',
    });

    expect(projectFilePaths(root)).toEqual(['README.md', 'src/a.mjs', 'src/deep/b.mjs']);
  });

  it('trusts an empty listing when every file of the repository is ignored', () => {
    const root = gitProject({ 'a.log': '', 'sub/b.log': '' }, { ignored: ['*.log'] });

    expect(projectFilePaths(root)).toEqual([]);
    expect(projectFilePaths(path.join(root, 'sub'))).toEqual([]);
  });

  it('trusts the listing of a root whose files are ignored but whose folder is not', () => {
    const root = gitProject(
      { ...SOURCES, 'src/gen/x.generated': '' },
      { ignored: ['*.generated'] },
    );

    expect(relativeTo(root, projectFilesUnder(path.join(root, 'src/gen')))).toEqual([]);
  });

  it('keeps the ignored files of a source root when they are asked for', () => {
    const root = gitProject(
      { '.gitignore': 'src/\n', 'src/ignored.ts': '' },
      { tracked: ['.gitignore'] },
    );

    expect(projectFilePaths(path.join(root, 'src'), { includeIgnored: true })).toEqual([
      'ignored.ts',
    ]);
  });

  it('trusts an empty listing for a source root that the repository ignores', () => {
    const root = gitProject(
      { '.gitignore': 'src/\n', 'package.json': '{}', 'src/ignored.ts': '' },
      { tracked: ['.gitignore', 'package.json'] },
    );
    nestedClone(root, 'src/clone');

    expect(projectFilePaths(root)).toEqual(['.gitignore', 'package.json']);
    expect(projectFilesUnder(path.join(root, 'src'))).toEqual([]);
  });

  it('trusts the listing of an ignored root that holds one force-added file', () => {
    const root = gitProject(
      { ...SOURCES, 'scratch/x.mjs': '', 'scratch/forced.mjs': '' },
      { ignored: ['scratch/'], tracked: ['scratch/forced.mjs'] },
    );

    expect(projectFilePaths(path.join(root, 'scratch'))).toEqual(['forced.mjs']);
    expect(projectFilePaths(root)).toEqual([
      'README.md',
      'scratch/forced.mjs',
      'src/a.mjs',
      'src/deep/b.mjs',
    ]);
  });

  it('drops tracked files that are missing and keeps the requested folder rules', () => {
    const root = gitProject(
      { ...SOURCES, 'src/deep/skip/e.mjs': '' },
      { tracked: ['src/a.mjs', 'src/deep/skip/e.mjs'] },
    );
    rmSync(path.join(root, 'src', 'a.mjs'));

    const options = {
      skipDirectory: (_absolute: string, entry: { readonly name: string }) => entry.name === 'skip',
    };

    expect(projectFilePaths(root, options)).toEqual(['README.md', 'src/deep/b.mjs']);
    expect(relativeTo(root, projectFilesUnder(path.join(root, 'src'), options))).toEqual([
      'src/deep/b.mjs',
    ]);
  });

  it('keeps only the files asked for, before the folder rules see them', () => {
    const root = gitProject({
      ...SOURCES,
      'src/deep/skip/e.mjs': '',
      'src/c.json': '',
      'data/d.json': '',
    });
    const seen: string[] = [];
    const options = {
      skipDirectory: (absolute: string, entry: { readonly name: string }) => {
        seen.push(path.relative(root, absolute));
        return entry.name === 'skip';
      },
      keepFile: (file: string) => file.endsWith('.mjs'),
    };

    expect(projectFilePaths(root, options)).toEqual(['src/a.mjs', 'src/deep/b.mjs']);
    expect(seen.toSorted()).toEqual(['src', 'src/deep', 'src/deep/skip']);
    expect(projectFilePaths(root, { ...options, includeIgnored: true })).toEqual([
      'src/a.mjs',
      'src/deep/b.mjs',
    ]);
  });

  it('keeps symbolic links out unless they are asked for', () => {
    const root = gitProject(SOURCES);
    symlinkSync(path.join(root, 'README.md'), path.join(root, 'link.md'));

    expect(projectFilePaths(root)).toEqual(['README.md', 'src/a.mjs', 'src/deep/b.mjs']);
    expect(projectFilePaths(root, { includeLinks: true })).toEqual([
      'README.md',
      'link.md',
      'src/a.mjs',
      'src/deep/b.mjs',
    ]);
  });

  it('lists an empty list for a folder that does not exist or is a file', () => {
    const root = gitProject(SOURCES);

    expect(projectFilePaths(path.join(root, 'missing'))).toEqual([]);
    expect(projectFilePaths(path.join(root, 'README.md'))).toEqual([]);
  });
});

describe('projectFilePaths with ignored files kept', () => {
  it('still skips nested checkouts, the requested folders and the Git folder', () => {
    const root = gitProject(
      { ...SOURCES, 'src/generated/g.mjs': '', 'node_modules/pkg/i.mjs': '' },
      { ignored: ['src/generated/', 'node_modules/'] },
    );
    nestedClone(root, 'clone');

    expect(
      projectFilePaths(root, {
        includeIgnored: true,
        skipDirectory: (_, entry) => entry.name === 'node_modules',
      }),
    ).toEqual(['README.md', 'src/a.mjs', 'src/deep/b.mjs', 'src/generated/g.mjs']);
  });

  it('leaves out the files and folders that running checks keep in the project', () => {
    const root = gitProject({
      ...SOURCES,
      'src/.nitpicker-diff-graph-1.config.mjs': '',
      '.nitpicker-diff-folder/c.mjs': '',
      '.nitpicker-other.mjs': '',
    });

    expect(projectFilePaths(root, { includeIgnored: true })).toEqual([
      '.nitpicker-other.mjs',
      'README.md',
      'src/a.mjs',
      'src/deep/b.mjs',
    ]);
  });
});

describe('projectFilesUnderEach', () => {
  it('lists each root in turn, in one repository or not', () => {
    const root = gitProject(SOURCES);
    const outside = outsideGit({ 'x.mjs': '' });

    expect(
      projectFilesUnderEach([path.join(root, 'src'), path.join(root, 'src/deep'), outside]),
    ).toEqual([
      path.join(root, 'src/a.mjs'),
      path.join(root, 'src/deep/b.mjs'),
      path.join(root, 'src/deep/b.mjs'),
      path.join(outside, 'x.mjs'),
    ]);
  });
});

describe('projectFilePaths outside Git', () => {
  it('walks the tree, skipping nested repositories and the requested folders', () => {
    const root = outsideGit({
      ...SOURCES,
      'agent/.git/HEAD': '',
      'agent/src/c.mjs': '',
      'linked/.git': 'gitdir: /nonexistent\n',
      'linked/src/d.mjs': '',
      'node_modules/pkg/index.mjs': '',
    });

    expect(
      relativeTo(
        root,
        projectFilesUnder(root, { skipDirectory: (_, entry) => entry.name === 'node_modules' }),
      ),
    ).toEqual(['README.md', 'src/a.mjs', 'src/deep/b.mjs']);
  });

  it('answers an empty list for a folder that does not exist', () => {
    const root = outsideGit(SOURCES);

    expect(projectFilesUnder(path.join(root, 'missing'))).toEqual([]);
  });

  it('keeps the files of a folder that a broken checkout marker covers', () => {
    const root = outsideGit({ ...SOURCES, '.git': 'gitdir: /nonexistent\n' });

    expect(projectFilePaths(root)).toEqual(['README.md', 'src/a.mjs', 'src/deep/b.mjs']);
  });
});

describe('the cached listing of a tree', () => {
  const ORIGINAL_TIME = 1_600_000_000.5;
  const CHANGED_TIME = 1_600_000_100.5;
  const FILES = ['a/f.txt', 'b/g.txt'];

  function agedTop(): string {
    const top = temporaryRoot();
    mkdirSync(path.join(top, 'a'));
    mkdirSync(path.join(top, 'b'));
    for (const folder of ['a', 'b', '']) {
      utimesSync(path.join(top, folder), ORIGINAL_TIME, ORIGINAL_TIME);
    }
    return top;
  }

  function listing(submodules: readonly string[] = []): TreeListing {
    return {
      files: FILES,
      links: new Set<string>(),
      submodules: new Set(submodules),
      gitPaths: [],
    };
  }

  function relistedAfterChange(
    { top, submodules }: { top: string; submodules: readonly string[] },
    relisted: ListedEntry[] | undefined,
  ) {
    const load = vi.fn(() => listing(submodules));
    const relist = vi.fn(() => relisted);
    cachedTree(top, { load, relist });
    writeFileSync(path.join(top, 'a', 'new.txt'), '');
    utimesSync(path.join(top, 'a'), CHANGED_TIME, CHANGED_TIME);
    const tree = cachedTree(top, { load, relist });
    return { tree, loads: load.mock.calls.length, relists: relist.mock.calls };
  }

  it('patches the files of a changed folder without listing the whole tree again', () => {
    const top = agedTop();
    const entries = [
      { file: 'a/new.txt', kind: 'file' },
      { file: 'a/link', kind: 'link' },
    ];
    const { tree, loads, relists } = relistedAfterChange({ top, submodules: [] }, entries);

    expect(tree?.files).toEqual(['a/link', 'a/new.txt', 'b/g.txt']);
    expect([...(tree?.links ?? [])]).toEqual(['a/link']);
    expect(loads).toBe(1);
    expect(relists).toEqual([[top, ['a']]]);
  });

  it('lists the whole tree again when the folder cannot be listed', () => {
    const { loads } = relistedAfterChange({ top: agedTop(), submodules: [] }, undefined);

    expect(loads).toBe(2);
  });

  it('patches the changed folder when a submodule lies elsewhere', () => {
    const top = agedTop();
    const { loads } = relistedAfterChange({ top, submodules: [path.join(top, 'b')] }, [
      { file: 'a/new.txt', kind: 'file' },
    ]);

    expect(loads).toBe(1);
  });

  it.each([['a'], ['a/inner'], ['']])(
    'lists the whole tree again when the changed folder meets the submodule at %j',
    (submodule) => {
      const top = agedTop();
      const { loads } = relistedAfterChange(
        { top, submodules: [path.join(top, ...submodule.split('/'))] },
        [{ file: 'a/new.txt', kind: 'file' }],
      );

      expect(loads).toBe(2);
    },
  );
});
