import { mkdirSync, symlinkSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useProjectFixtures } from '../../../core/diff/git/test-support/projects/project-fixtures.mts';
import { foldersUnder } from './walked-folders.mts';

const { temporaryRoot } = useProjectFixtures();

function tree(): string {
  const top = temporaryRoot();
  for (const folder of ['.git/objects', 'src/deep', 'empty/inner', 'node_modules/package']) {
    mkdirSync(path.join(top, folder), { recursive: true });
  }
  writeFileSync(path.join(top, 'src', 'a.ts'), '');
  symlinkSync(path.join(top, 'src'), path.join(top, 'linked'));
  return top;
}

describe('the folders of a checkout', () => {
  it('lists every folder below the start, empty ones too, but no link and nothing of git', () => {
    const top = tree();

    const folders = foldersUnder({ top, isSkipped: (folder) => folder === 'node_modules' }, '.');

    expect(folders.toSorted()).toEqual(['.', 'empty', 'empty/inner', 'src', 'src/deep']);
  });

  it('walks from a folder inside the checkout', () => {
    const folders = foldersUnder({ top: tree(), isSkipped: () => false }, 'empty');

    expect(folders).toEqual(['empty', 'empty/inner']);
  });

  it('keeps a start that is gone and finds nothing below it', () => {
    const folders = foldersUnder({ top: tree(), isSkipped: () => false }, 'missing');

    expect(folders).toEqual(['missing']);
  });
});
