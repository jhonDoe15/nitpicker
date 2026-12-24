import { describe, expect, it } from 'vitest';
import { fixtureGit, useGitFixtures } from '../../../git/test-support/git-repository.mts';
import { filesMentioning, textsOf } from './git-sources.mts';

const { createGitRepository } = useGitFixtures();

function sideOf(files: Readonly<Record<string, string>>) {
  const { root } = createGitRepository(files);
  const tree = new Map(
    Object.keys(files).map((file) => [
      file,
      fixtureGit(root, ['rev-parse', `HEAD:${file}`]).trim(),
    ]),
  );
  return { repositoryRoot: root, sha: 'HEAD', scope: '', tree };
}

describe('reading a side of a move', () => {
  it('leaves out a file too large to read', () => {
    const side = sideOf({ 'A.java': 'class A {}\n', 'B.java': `//${'b'.repeat(1_000_000)}\n` });

    expect(textsOf(side, ['A.java', 'B.java'])).toEqual(new Map([['A.java', 'class A {}\n']]));
  });

  it('gives no answer when the search itself fails', () => {
    const side = sideOf({ 'A.java': 'class A {}\n' });

    expect(filesMentioning({ ...side, sha: 'no-such-commit' }, ['com.acme.A'])).toBeUndefined();
  });
});
