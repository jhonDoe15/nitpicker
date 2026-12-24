import { lstatSync, readFileSync, readlinkSync, symlinkSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { commit, useGitFixtures } from '../../diff/git/test-support/git-repository.mts';
import { withBaseTree } from './base-tree.mts';

const git = useGitFixtures();

function headOf(files: Record<string, string>, link?: string) {
  const { root, baseSha } = git.createGitRepository(files, { prefix: 'nitpicker-base-tree-' });
  if (link === undefined) {
    return { repositoryRoot: root, mergeBaseSha: baseSha };
  }
  symlinkSync(link, path.join(root, 'linked.json'));
  commit(root, 'link');
  return { repositoryRoot: root, mergeBaseSha: 'HEAD' };
}

describe('the tree of the base', () => {
  it('writes plan files with their text, sources empty and symlinks as links', () => {
    const query = headOf(
      { 'a.json': '{}', 'src/a.ts': 'export {};\n', 'readme.md': 'x' },
      'a.json',
    );

    const tree = withBaseTree(query, ({ root, files }) => ({
      files,
      texts: ['a.json', 'src/a.ts'].map((file) => readFileSync(path.join(root, file), 'utf8')),
      link: readlinkSync(path.join(root, 'linked.json')),
      isLink: lstatSync(path.join(root, 'linked.json')).isSymbolicLink(),
    }));

    expect(tree).toEqual({
      files: ['a.json', 'linked.json', 'readme.md', 'src/a.ts'],
      texts: ['{}', ''],
      link: 'a.json',
      isLink: true,
    });
  });

  it('reads no blob when the tree holds no plan file', () => {
    const files = withBaseTree(headOf({ 'readme.md': 'x' }), (tree) => tree.files);

    expect(files).toEqual(['readme.md']);
  });

  it('fails when Git cannot list the base or cannot start', () => {
    const { repositoryRoot } = headOf({});
    const missing = path.join(repositoryRoot, 'missing');

    expect(() => withBaseTree({ repositoryRoot, mergeBaseSha: 'nope' }, () => 0)).toThrow(
      /^git ls-tree -r -z --full-tree nope failed: fatal: /u,
    );
    expect(() => withBaseTree({ repositoryRoot: missing, mergeBaseSha: 'HEAD' }, () => 0)).toThrow(
      'spawnSync git ENOENT',
    );
  });
});
