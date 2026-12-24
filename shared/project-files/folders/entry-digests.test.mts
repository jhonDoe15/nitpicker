import { createHash } from 'node:crypto';
import { mkdtempSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { createServer } from 'node:net';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { useTempProjects } from '../../test-support/temp-projects.mts';
import { folderMarks, hasStampedEntries, stampedDigest, timeOf } from './entry-digests.mts';

const projectWith = useTempProjects('nitpicker-entry-digests-');

function digestOf(entries: readonly string[]): string {
  return createHash('sha256').update(entries.join('\0')).digest('base64url').slice(0, 22);
}

describe('the digest of a folder stamped at a time', () => {
  it('is the digest of its entries while the stamp still holds', () => {
    const folder = projectWith({ 'a.txt': '', 'b.txt': '' });
    const time = statSync(folder).mtimeMs;

    expect(stampedDigest({ folder, time, isSettled: true })).toBe(digestOf(['fa.txt', 'fb.txt']));
  });

  it('is unknown when the folder changed after the stamp or was not settled', () => {
    const folder = projectWith({ 'a.txt': '' });
    const time = statSync(folder).mtimeMs;

    expect(stampedDigest({ folder, time: time - 1, isSettled: true })).toBe('');
    expect(stampedDigest({ folder, time, isSettled: false })).toBe('');
  });
});

it('gives a file that is absent no time, and fails for one that cannot be looked at', () => {
  const folder = projectWith({ 'a.txt': '' });

  expect(timeOf(path.join(folder, 'gone'))).toBe(-1);
  expect(() => timeOf(path.join(folder, 'x'.repeat(300)))).toThrow('ENAMETOOLONG');
});

it('marks the folders inside a folder, and none inside one that cannot be read', () => {
  const folder = projectWith({ 'a.txt': '', 'b/c.txt': '' });

  expect(folderMarks(folder)).toEqual([`d${String(statSync(path.join(folder, 'b')).ino)}:b`]);
  expect(folderMarks(path.join(folder, 'gone'))).toEqual([]);
});

describe.skipIf(process.platform === 'win32')('a folder with a socket', () => {
  const folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-entry-socket-'));
  const server = createServer();

  beforeAll(async () => {
    writeFileSync(path.join(folder, 'a.txt'), '');
    await new Promise<void>((resolve) => {
      server.listen(path.join(folder, 'socket'), resolve);
    });
  });

  afterAll(() => {
    rmSync(folder, { recursive: true, force: true });
  });

  it('marks an entry that is not a file, folder or link', async () => {
    const digest = stampedDigest({ folder, time: statSync(folder).mtimeMs, isSettled: true });
    await new Promise((resolve) => {
      server.close(resolve);
    });

    expect(digest).toBe(digestOf(['fa.txt', 'osocket']));
    expect(hasStampedEntries(folder, digest)).toBe(false);
  });
});
