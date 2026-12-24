import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { writeFiles } from '../../../diff/git/test-support/fixture-files.mts';
import { useGitFixtures } from '../../../diff/git/test-support/git-repository.mts';
import { replaceIfUnchanged } from './safe-write.mts';

const { temporaryRoot } = useGitFixtures();

describe('replaceIfUnchanged', () => {
  it('writes only over the bytes it expects', () => {
    const root = temporaryRoot('nitpicker-safe-write-');
    writeFiles(root, { 'a.txt': 'old' });
    const file = path.join(root, 'a.txt');

    expect([
      replaceIfUnchanged(file, undefined, 'new'),
      replaceIfUnchanged(file, Buffer.from('other'), 'new'),
      replaceIfUnchanged(path.join(root, 'gone.txt'), Buffer.from('old'), 'new'),
      replaceIfUnchanged(file, Buffer.from('old'), 'new'),
    ]).toEqual([false, false, false, true]);
    expect(readFileSync(file, 'utf8')).toBe('new');
    expect(() => replaceIfUnchanged(root, Buffer.from('old'), 'new')).toThrow('EISDIR');
  });
});
