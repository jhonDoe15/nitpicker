import { chmodSync, mkdirSync, symlinkSync, writeFileSync } from 'node:fs';
import { userInfo } from 'node:os';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../shared/test-support/temp-projects.mts';
import {
  isPrivateFolder,
  privateCacheFolder,
  temporaryCacheFolder,
  writableFolder,
} from './writable-folder.mts';

const projectWith = useTempProjects('nitpicker-writable-folder-');

function blocked(root: string): string {
  writeFileSync(path.join(root, 'file'), '');
  return path.join(root, 'file', 'cache');
}

describe('the folder a cache is written to', () => {
  it('is the preferred one when it can be written', () => {
    const root = projectWith({ keep: '' });
    const preferred = path.join(root, 'preferred');

    expect(writableFolder(preferred, { fallback: path.join(root, 'fallback') })).toBe(preferred);
  });

  it('is the fallback when the preferred one cannot be written', () => {
    const root = projectWith({ keep: '' });
    const fallback = path.join(root, 'fallback');

    expect(writableFolder(blocked(root), { fallback })).toBe(fallback);
  });

  it('is nothing when neither can be written', () => {
    const root = projectWith({ keep: '' });
    const preferred = blocked(root);

    expect(writableFolder(preferred, { fallback: preferred })).toBeUndefined();
  });

  it('is the preferred one for an entry it already holds, even when it cannot be written', () => {
    const root = projectWith({ 'filled/tools/keep': '' });
    const filled = path.join(root, 'filled');
    chmodSync(filled, 0o555);
    try {
      expect(privateCacheFolder(filled, 'tools')).toBe(filled);
    } finally {
      chmodSync(filled, 0o755);
    }
  });

  it('sits under the temporary folder, one for each user', () => {
    expect(temporaryCacheFolder('/scratch')).toMatch(/^.scratch.nitpicker-cache-.+$/u);
  });
});

describe.skipIf(process.platform === 'win32')('a fallback another user could have planted', () => {
  it('is refused when others may write to it', () => {
    const root = projectWith({ keep: '' });
    const shared = path.join(root, 'shared');
    mkdirSync(shared);
    chmodSync(shared, 0o777);

    expect(writableFolder(blocked(root), { fallback: shared })).toBeUndefined();
  });

  it('is refused when it is a link', () => {
    const root = projectWith({ keep: '' });
    const link = path.join(root, 'link');
    symlinkSync(root, link);

    expect(isPrivateFolder(link)).toBe(false);
  });
});

describe('a system without user ids', () => {
  it('names the cache after the user and accepts the folder', () => {
    const root = projectWith({ keep: '' });
    const getuid = Object.getOwnPropertyDescriptor(process, 'getuid');
    Object.defineProperty(process, 'getuid', { value: undefined, configurable: true });
    try {
      expect([temporaryCacheFolder('/scratch'), isPrivateFolder(root)]).toEqual([
        path.join('/scratch', `nitpicker-cache-${userInfo().username}`),
        true,
      ]);
    } finally {
      Object.defineProperty(process, 'getuid', { ...getuid });
    }
  });
});
