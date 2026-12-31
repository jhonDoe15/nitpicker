import { mkdirSync, rmSync, symlinkSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { nestedCheckout, useGitCheckouts } from '../../diff/git/test-support/git-checkout.mts';
import { commit, fixtureGit, useGitFixtures } from '../../diff/git/test-support/git-repository.mts';
import { writeFiles } from '../../diff/git/test-support/fixture-files.mts';
import { tracedGit } from '../../projects/run/test-support/git-trace.mts';
import { commitSource, headCommit, workingTreeSource } from '../sources.mts';

const { createGitRepository, temporaryRoot } = useGitFixtures();
const { gitCheckout } = useGitCheckouts();

function repositoryWithLinks() {
  const { root } = createGitRepository({
    'shared/checkstyle.xml': '<module name="Checker"/>',
    'shared/second.xml': 'second',
    'outside.txt': 'outside',
    'app/inside.txt': 'inside',
  });
  mkdirSync(path.join(root, 'config/checkstyle'), { recursive: true });
  symlinkSync('../../shared/checkstyle.xml', path.join(root, 'config/checkstyle/checkstyle.xml'));
  symlinkSync('checkstyle/checkstyle.xml', path.join(root, 'config/chained.xml'));
  symlinkSync('../outside.txt', path.join(root, 'app/escape.txt'));
  symlinkSync('missing.xml', path.join(root, 'config/dangling.xml'));
  symlinkSync('loop-b', path.join(root, 'config/loop-a'));
  symlinkSync('loop-a', path.join(root, 'config/loop-b'));
  commit(root, 'links');
  return root;
}

const LINKS = [
  'config/checkstyle/checkstyle.xml',
  'config/chained.xml',
  'config/dangling.xml',
  'config/loop-a',
];

describe('a symbolic link in the sources', () => {
  it('is read through its target inside the tree in the merge base, the way the working tree reads it', () => {
    const root = repositoryWithLinks();
    const commitSha = fixtureGit(root, ['rev-parse', 'HEAD']).trim();

    const fromCommit = commitSource({ repositoryRoot: root, commitSha, projectRoot: root });
    const fromTree = workingTreeSource(root);

    expect(fromCommit.readMany(LINKS)).toEqual(
      new Map([
        ['config/checkstyle/checkstyle.xml', '<module name="Checker"/>'],
        ['config/chained.xml', '<module name="Checker"/>'],
      ]),
    );
    expect(fromTree.readMany(LINKS)).toEqual(fromCommit.readMany(LINKS));
  });

  it('is not followed out of the project folder, in either source', () => {
    const root = repositoryWithLinks();
    const commitSha = fixtureGit(root, ['rev-parse', 'HEAD']).trim();
    const project = path.join(root, 'app');

    const fromCommit = commitSource({ repositoryRoot: root, commitSha, projectRoot: project });
    const fromTree = workingTreeSource(project);

    expect(fromCommit.readMany(['escape.txt', 'inside.txt'])).toEqual(
      new Map([['inside.txt', 'inside']]),
    );
    expect(fromTree.readMany(['escape.txt', 'inside.txt'])).toEqual(
      fromCommit.readMany(['escape.txt', 'inside.txt']),
    );
  });
});

function changedAfterCommit(): ReturnType<typeof headCommit> {
  const { root } = createGitRepository({
    'app/kept.txt': 'kept',
    'app/edited.txt': 'before',
    'app/removed.txt': 'gone',
    'apps/other.txt': 'other',
  });
  writeFiles(root, { 'app/edited.txt': 'behind' });
  rmSync(path.join(root, 'app/removed.txt'));
  return headCommit(root);
}

describe('the files of a commit', () => {
  it.each(['project', 'repository'] as const)(
    'are read as committed (listed per %s)',
    (listing) => {
      const ref = changedAfterCommit();
      const source = commitSource({
        ...ref,
        listing,
        projectRoot: path.join(ref.repositoryRoot, 'app'),
      });

      const files = source.paths();

      expect(Object.fromEntries(source.readMany(files))).toEqual({
        'edited.txt': 'before',
        'kept.txt': 'kept',
        'removed.txt': 'gone',
      });
    },
  );

  it('are compared by the longer ids of a SHA-256 repository', () => {
    const root = path.join(temporaryRoot('nitpicker-sha256-'), 'project');
    writeFiles(root, { 'kept.txt': 'kept' });
    fixtureGit(root, ['init', '--quiet', '--object-format=sha256']);
    commit(root, 'first');
    const ref = headCommit(root);
    const questions = tracedGit(temporaryRoot, /built-in: git cat-file/u);

    const texts = commitSource({ ...ref, projectRoot: ref.repositoryRoot }).readMany(['kept.txt']);

    expect([texts, questions()]).toEqual([new Map([['kept.txt', 'kept']]), []]);
  });

  it('ask git for no text that the working tree still holds', () => {
    const { repositoryRoot, commitSha } = changedAfterCommit();
    const questions = tracedGit(temporaryRoot, /built-in: git cat-file/u);
    const source = commitSource({ repositoryRoot, commitSha, projectRoot: repositoryRoot });

    source.readMany(['app/kept.txt', 'apps/other.txt']);
    const unchanged = questions().length;
    source.readMany(['app/kept.txt', 'app/edited.txt']);

    expect([unchanged, questions().length]).toEqual([0, 1]);
  });

  it('are listed once for all projects that share the commit', () => {
    const { repositoryRoot, commitSha } = changedAfterCommit();
    const questions = tracedGit(temporaryRoot, /built-in: git ls-tree/u);

    const listed = ['app', 'apps'].map((project) =>
      commitSource({
        repositoryRoot,
        commitSha,
        listing: 'repository',
        projectRoot: path.join(repositoryRoot, project),
      }).paths(),
    );

    expect(listed.map((files) => files.length)).toEqual([3, 1]);
    expect(questions()).toHaveLength(1);
  });

  it('are listed per project in a clone that fetches missing files on demand', () => {
    const { repositoryRoot, commitSha } = changedAfterCommit();
    fixtureGit(repositoryRoot, ['config', 'remote.origin.promisor', 'true']);
    const questions = tracedGit(temporaryRoot, /built-in: git ls-tree/u);

    const listed = commitSource({
      repositoryRoot,
      commitSha,
      listing: 'repository',
      projectRoot: path.join(repositoryRoot, 'app'),
    }).paths();

    expect(listed).toHaveLength(3);
    expect(questions().map((question) => question.split(' ').at(-1))).toEqual(['app/']);
  });
});

describe('the paths of the working tree', () => {
  it('are the files of the Git checkout and its links, not ignored folders or nested checkouts', () => {
    const root = gitCheckout(
      {
        'config/checkstyle.xml': '<module/>',
        'scratch/checkstyle.xml': '<module/>',
        ...nestedCheckout('agent', { 'checkstyle.xml': '<module/>' }),
      },
      ['scratch/'],
    );
    symlinkSync('checkstyle.xml', path.join(root, 'config/link.xml'));

    expect(workingTreeSource(root).paths().toSorted()).toEqual([
      'config/checkstyle.xml',
      'config/link.xml',
    ]);
  });
});

describe('the head commit of a folder outside any repository', () => {
  it('fails with the git command and its message', () => {
    const root = temporaryRoot('no-repository-');

    expect(() => headCommit(root)).toThrow(`git rev-parse --show-toplevel failed in ${root}: `);
  });
});

describe('a path the file system cannot look up', () => {
  it('fails instead of reading as missing', () => {
    const source = workingTreeSource(temporaryRoot('long-name-'));

    expect(() => source.readMany(['x'.repeat(300)])).toThrow('ENAMETOOLONG');
  });
});
