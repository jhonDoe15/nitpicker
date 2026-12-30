import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../test-support/git-repository.mts';
import { hostRefusal, type MemoryHost, sizeRefusal, treeSize } from './memory-room.mts';

const MIB = 1024 ** 2;
const { createGitRepository } = useGitFixtures();

function shm(options = 'rw,nosuid,nodev'): () => string {
  return () => `proc /proc proc rw 0 0\ntmpfs /dev/shm tmpfs ${options} 0 0\n`;
}

const ROOMY: MemoryHost = {
  platform: 'linux',
  mounts: shm(),
  free: () => ({ bytes: 4000 * MIB, files: 100_000 }),
  canWrite: () => true,
  available: () => 9000 * MIB,
  admitted: () => 12_000,
};

describe('whether this machine keeps a checkout in memory', () => {
  it.each<[string, Partial<MemoryHost>, string | undefined]>([
    ['has room', {}, undefined],
    ['runs macOS', { platform: 'darwin' }, 'only Linux has a folder in memory'],
    ['has a folder on disk there', { mounts: () => '' }, '/dev/shm is not in memory'],
    [
      'starts no programs there',
      { mounts: shm('rw,noexec') },
      '/dev/shm is mounted noexec, and a tool may start a program of the project',
    ],
    ['may not write there', { canWrite: () => false }, '/dev/shm is not writable'],
    [
      'is a container with the usual 64 MB',
      { free: () => ({ bytes: 64 * MIB, files: 100_000 }) },
      '/dev/shm has 64 MB free, less than 256 MB',
    ],
  ])('one that %s', (_case, host, refusal) => {
    expect(hostRefusal({ ...ROOMY, ...host })).toBe(refusal);
  });
});

describe('whether a checkout fits in memory', () => {
  const size = { bytes: 300 * MIB, files: 40_000 };

  it.each<[string, Partial<MemoryHost>, string | undefined]>([
    ['has room', {}, undefined],
    [
      'has less than twice its size free',
      { free: () => ({ bytes: 599 * MIB, files: 100_000 }) },
      '/dev/shm has 599 MB free for a checkout of 300 MB',
    ],
    [
      'runs out of files first',
      { free: () => ({ bytes: 4000 * MIB, files: 79_999 }) },
      '/dev/shm has 4000 MB free for a checkout of 300 MB',
    ],
    ['counts no files', { free: () => ({ bytes: 4000 * MIB, files: 0 }) }, undefined],
    [
      'needs its memory for the checks',
      { available: () => 6299 * MIB },
      '6299 MB of memory are free, and the checks need 6000 MB beside a checkout of 300 MB',
    ],
    ['does not say how much is free', { available: () => undefined }, undefined],
  ])('one on a machine that %s', (_case, host, refusal) => {
    expect(sizeRefusal(size, { ...ROOMY, ...host })).toBe(refusal);
  });

  it('counts the whole pages of every file of the commit', () => {
    const { root, baseSha } = createGitRepository({
      'a.txt': 'a',
      'deep/b.txt': 'b'.repeat(4097),
    });

    expect(treeSize(root, baseSha)).toEqual({ bytes: 3 * 4096, files: 2 });
  });
});
