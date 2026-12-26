import { describe, expect, it } from 'vitest';
import { commit, fixtureGit, useGitFixtures } from '../../../git/test-support/git-repository.mts';
import { renameFile, writeFiles } from '../../../git/test-support/fixture-files.mts';
import {
  filesMentioning,
  packagesOf,
  textsOf,
  treeEntries,
} from '../../../comparison/moved-names/declared/git-sources.mts';
import { readMovedPackages } from '../../../comparison/moved-names/packages/read-moved-packages.mts';

const { createGitRepository } = useGitFixtures();

describe('source files read from a commit', () => {
  const repository = () => {
    const { root, baseSha } = createGitRepository({
      'a/A.java': 'package a;\nclass A {}\n',
      'a/Braced.java': 'package a {\n}\n',
    });
    const place = { repositoryRoot: root, sha: baseSha, scope: '' };
    return { ...place, tree: treeEntries(place) };
  };

  it('reads nothing for a file the commit does not hold', () => {
    expect(textsOf(repository(), ['missing.java'])).toStrictEqual(new Map());
  });

  it('declares no package for a file with a braced clause', () => {
    expect(packagesOf(repository(), ['a/A.java', 'a/Braced.java'])).toStrictEqual(
      new Map([['a/A.java', 'a']]),
    );
  });

  it('searches for nothing without a name', () => {
    expect(filesMentioning(repository(), [''])).toStrictEqual([]);
  });

  it('finds no file for a name the commit never mentions', () => {
    expect(filesMentioning(repository(), ['shop.Missing'])).toStrictEqual([]);
  });

  it('cannot tell which files mention a name in a commit git cannot read', () => {
    expect(filesMentioning({ ...repository(), sha: 'missing' }, ['a'])).toBeUndefined();
  });
});

describe('a move next to a file whose package cannot be read', () => {
  it('claims no package moves', () => {
    const source = (name: string) => `package old.place;\nclass ${name} {}\n`;
    const { root, baseSha } = createGitRepository({
      'old/place/A.java': source('A'),
      'old/place/B.java': source('B'),
      'other/Uses.java': 'package place {\n}\n',
    });
    const renames: [string, string][] = ['A', 'B'].map((name) => [
      `old/place/${name}.java`,
      `new/place/${name}.java`,
    ]);
    for (const [from, to] of renames) {
      renameFile(root, from, to);
      writeFiles(root, { [to]: `package new.place;\nclass ${to.slice(-6, -5)} {}\n` });
    }
    commit(root, 'move');
    const headSha = fixtureGit(root, ['rev-parse', 'HEAD']).trim();

    const { packages } = readMovedPackages(
      { files: new Map(renames) },
      {
        repositoryRoot: root,
        mergeBaseSha: baseSha,
        headSha,
        projectRelativePath: '.',
        baseProjectRelativePath: '.',
      },
    );

    expect(packages).toStrictEqual(new Map());
  });
});
