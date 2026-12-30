import { mkdirSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useProjectFixtures } from '../../../core/diff/git/test-support/projects/project-fixtures.mts';
import { foldersUnder } from '../folders/walked-folders.mts';
import { neutralGit } from '../git-command.mts';
import type { ReadFolders, TreeListing } from '../project-files-types.mts';
import { ignoredFolders, loadTree } from '../repository-listing.mts';
import { trackedTree } from './tracked-tree.mts';

const { gitProject } = useProjectFixtures();
const FILES = { '.gitignore': 'out/\n', 'src/a.ts': '', 'src/deep/ü b\n.ts': '' };
const ODD_NAME = Buffer.from([0x73, 0x72, 0x63, 0x2f, 0xff, 0x2e, 0x74, 0x73]);

function checkout(files: Readonly<Record<string, string>> = FILES): string {
  const top = gitProject(files);
  symlinkSync('a.ts', path.join(top, 'src', 'link.ts'));
  writeFileSync(Buffer.concat([Buffer.from(`${top}/`), ODD_NAME]), '');
  neutralGit(top, ['add', '--all']);
  return top;
}

function walked(top: string, skipped: readonly string[]): ReadFolders {
  const read = new Map<string, Parameters<NonNullable<Walk['onRead']>>[1]>();
  foldersUnder(
    {
      top,
      isSkipped: (folder) => skipped.includes(folder),
      onRead: (folder, entries) => read.set(folder, entries),
    },
    '.',
  );
  return read;
}

type Walk = Parameters<typeof foldersUnder>[0];

function askedOfGit(top: string): TreeListing | undefined {
  return loadTree(top, walked(top, ignoredFolders(top) ?? []));
}

function fromFolders(top: string): TreeListing | undefined {
  return trackedTree(top, walked(top, []));
}

describe('the files of a finished checkout', () => {
  it('are those git names when it compares each with its index', () => {
    const top = checkout();

    expect(fromFolders(top)).toEqual(askedOfGit(top));
    expect(fromFolders(top)?.links).toEqual(new Set(['src/link.ts']));
  });

  it('include one whose content changed, and leave out a repository inside', () => {
    const top = checkout();
    writeFileSync(path.join(top, 'src', 'a.ts'), 'changed\n');
    mkdirSync(path.join(top, 'nested', '.git'), { recursive: true });
    writeFileSync(path.join(top, 'nested', '.git', 'HEAD'), 'ref: refs/heads/main\n');
    writeFileSync(path.join(top, 'nested', 'b.ts'), '');

    expect(fromFolders(top)).toEqual(askedOfGit(top));
  });

  it.each<[string, (top: string) => void]>([
    ['an untracked file', (top) => writeFileSync(path.join(top, 'src', 'new.ts'), '')],
    [
      'an ignored file',
      (top) => {
        mkdirSync(path.join(top, 'out'));
        writeFileSync(path.join(top, 'out', 'a.js'), '');
      },
    ],
    ['a missing file', (top) => rmSync(path.join(top, 'src', 'a.ts'))],
    [
      'a file where a link is tracked',
      (top) => {
        rmSync(path.join(top, 'src', 'link.ts'));
        writeFileSync(path.join(top, 'src', 'link.ts'), 'a.ts');
      },
    ],
    [
      'a submodule',
      (top) => {
        const commit = '1'.repeat(40);
        mkdirSync(path.join(top, 'module'));
        neutralGit(top, ['update-index', '--add', '--cacheinfo', `160000,${commit},module`]);
      },
    ],
  ])('are left to git in a tree with %s', (_case, change) => {
    const top = checkout();
    change(top);

    expect(fromFolders(top)).toBeUndefined();
  });
});
