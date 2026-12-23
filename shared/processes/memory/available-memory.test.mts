import { describe, expect, it } from 'vitest';
import { availableMemory, ledgerMegabytes, runMemoryMegabytes } from './available-memory.mts';
import { admissionMemoryMegabytes } from './node-heap.mts';

const MIB = 1024 ** 2;
const GIB = 1024 ** 3;

function linux(files: Readonly<Record<string, string>>, free: number = 10 * GIB) {
  return availableMemory({
    platform: 'linux',
    total: 16 * GIB,
    free,
    read: (file) => files[file],
  });
}

describe('availableMemory', () => {
  it('takes what Linux reports as available without a container limit', () => {
    expect(linux({ '/sys/fs/cgroup/memory.max': 'max' })).toBe(10 * GIB);
  });

  it('takes the room left in the own version 2 group, counting reusable file pages', () => {
    const own = '/sys/fs/cgroup/job';

    expect(
      linux({
        '/proc/self/cgroup': '0::/job',
        [`${own}/memory.max`]: String(8 * GIB),
        [`${own}/memory.current`]: String(5 * GIB),
        [`${own}/memory.stat`]: `anon 1\ninactive_file ${String(2 * GIB)}`,
      }),
    ).toBe(5 * GIB);
  });

  it('takes the room left in a version 1 group', () => {
    const root = '/sys/fs/cgroup/memory';

    expect(
      linux({
        '/proc/self/cgroup': '5:cpu:/\n4:memory:/',
        [`${root}/memory.limit_in_bytes`]: String(4 * GIB),
        [`${root}/memory.usage_in_bytes`]: String(GIB),
      }),
    ).toBe(3 * GIB);
  });

  it('takes the free memory on Windows and leaves macOS unknown', () => {
    const host = { total: 16 * GIB, free: 6 * GIB, read: () => undefined };

    expect(availableMemory({ ...host, platform: 'win32' })).toBe(6 * GIB);
    expect(availableMemory({ ...host, platform: 'darwin' })).toBeUndefined();
  });
});

describe('ledgerMegabytes', () => {
  const whole = admissionMemoryMegabytes(16 * GIB);

  it('keeps the whole ledger on an idle or unmeasured machine', () => {
    expect(ledgerMegabytes(16 * GIB, 15 * GIB)).toBe(whole);
    expect(ledgerMegabytes(16 * GIB, undefined)).toBe(whole);
  });

  it('lowers the ledger to what is available, and no further than half', () => {
    expect(ledgerMegabytes(16 * GIB, 9000 * MIB)).toBe(9000);
    expect(ledgerMegabytes(16 * GIB, GIB)).toBe(Math.floor(whole / 2));
  });
});

describe('runMemoryMegabytes', () => {
  it('is sized once for the run', () => {
    expect(runMemoryMegabytes()).toBe(runMemoryMegabytes());
  });
});
