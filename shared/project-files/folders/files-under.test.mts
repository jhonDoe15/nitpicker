import { describe, expect, it } from 'vitest';
import { byText } from '../../text-order/by-text.mts';
import { filesUnderFolder, foldersOf } from './files-under.mts';

const FILES = ['a', 'a-b/x', 'a.x', 'a/b', 'a/c/d', 'a0', 'ab/x', 'b/a/x'].toSorted(byText);

describe('filesUnderFolder', () => {
  it('returns only the files inside the folder, not its name siblings', () => {
    expect(filesUnderFolder(FILES, 'a')).toEqual(['a/b', 'a/c/d']);
    expect(filesUnderFolder(FILES, 'a/c')).toEqual(['a/c/d']);
  });

  it('returns nothing for a folder that holds no listed file', () => {
    expect(filesUnderFolder(FILES, 'c')).toEqual([]);
    expect(filesUnderFolder([], 'a')).toEqual([]);
  });
});

describe('foldersOf', () => {
  it('names the root and every folder on the way to a file once', () => {
    expect(foldersOf(['a/b/x', 'a/b/y', 'z']).toSorted(byText)).toEqual(['.', 'a', 'a/b']);
  });
});
