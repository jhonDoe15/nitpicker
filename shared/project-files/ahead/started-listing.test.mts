import { readdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { useProjectFixtures } from '../../../core/diff/git/test-support/projects/project-fixtures.mts';
import { neutralGit, withGitAnswers } from '../git-command.mts';
import { listTreeForRun, projectFilePaths, startProjectListing } from '../project-files.mts';
import { withFrozenListings } from '../scope/frozen-checks.mts';
import { STORED_LISTINGS_VARIABLE } from '../stored/stored-listings.mts';

const { gitProject, temporaryRoot } = useProjectFixtures();
const FILES = { 'src/a.ts': '', 'src/deep/b.ts': '' };

function storedIn(): string {
  const directory = temporaryRoot();
  vi.stubEnv(STORED_LISTINGS_VARIABLE, directory);
  return directory;
}

afterEach(() => {
  vi.unstubAllEnvs();
});

describe('a listing started before anyone asks for files', () => {
  it('is waited for, and is the listing the process would make itself', () => {
    const top = gitProject(FILES);
    const alone = projectFilePaths(top);
    const directory = storedIn();

    startProjectListing(path.join(top, 'src'));

    expect(projectFilePaths(top)).toEqual(alone);
    expect(readdirSync(directory)).toHaveLength(1);
  });

  it('shows a file that appeared after it was made', () => {
    const top = gitProject(FILES);
    storedIn();
    startProjectListing(top);
    projectFilePaths(top);
    writeFileSync(path.join(top, 'src', 'c.ts'), '');

    expect(projectFilePaths(top)).toEqual(['src/a.ts', 'src/c.ts', 'src/deep/b.ts']);
  });

  it('serves a frozen phase before it is stamped, and the next phase with its stamps', () => {
    const top = gitProject(FILES);
    const alone = projectFilePaths(top);
    const directory = storedIn();
    startProjectListing(top);

    const [frozen, stored] = withFrozenListings(() => [
      projectFilePaths(top),
      projectFilePaths(path.join(top, 'src')),
    ]);
    writeFileSync(path.join(top, 'src', 'c.ts'), '');
    const next = withFrozenListings(() => projectFilePaths(top));

    expect([frozen, stored]).toEqual([alone, ['a.ts', 'deep/b.ts']]);
    expect(next).toEqual(['src/a.ts', 'src/c.ts', 'src/deep/b.ts']);
    expect(readdirSync(directory)).toHaveLength(1);
  });

  it('does nothing outside a repository', () => {
    const directory = storedIn();

    startProjectListing(temporaryRoot());

    expect(readdirSync(directory)).toEqual([]);
  });

  it('leaves out the files of a repository inside', async () => {
    const top = gitProject({ ...FILES, 'nested/.git': 'gitdir: elsewhere\n', 'nested/x.ts': '' });
    storedIn();

    await listTreeForRun(top);

    expect(projectFilePaths(top)).toEqual(['src/a.ts', 'src/deep/b.ts']);
  });
});

describe('questions put to git side by side', () => {
  it('are answered without asking git again, and only within the call', async () => {
    const top = gitProject(FILES);
    const query = ['ls-files', '-z'];

    const inside = await withGitAnswers(top, [query], () => {
      neutralGit(top, ['add', 'src/a.ts']);
      return neutralGit(top, query)?.stdout;
    });

    expect(inside).toBe('');
    expect(neutralGit(top, query)?.stdout).toBe('src/a.ts\0');
  });

  it('say why when git refuses one', async () => {
    const top = gitProject(FILES);
    const query = ['ls-files', '--no-such-option'];

    await expect(withGitAnswers(top, [query], () => neutralGit(top, query))).rejects.toThrow(
      /^git ls-files failed in /u,
    );
  });
});
