import { describe, expect, it } from 'vitest';
import {
  availableMemory,
  ledgerMegabytes,
  plannedMemory,
  runMemoryEnvironment,
  runMemoryMegabytes,
  runMemoryShare,
  serverLeaseCap,
} from './available-memory.mts';
import { admissionMemoryMegabytes } from './node-heap.mts';

const MIB = 1024 ** 2;
const GIB = 1024 ** 3;

function linux(files: Readonly<Record<string, string>>, free: number = 10 * GIB) {
  return availableMemory({
    platform: 'linux',
    physical: 16 * GIB,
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

  it('takes the tightest limit on the way up to the root', () => {
    const root = '/sys/fs/cgroup';

    expect(
      linux({
        '/proc/self/cgroup': '0::/slice/job',
        [`${root}/slice/memory.max`]: String(4 * GIB),
        [`${root}/slice/memory.current`]: String(3 * GIB),
        [`${root}/slice/job/memory.high`]: String(8 * GIB),
        [`${root}/slice/job/memory.current`]: String(2 * GIB),
      }),
    ).toBe(GIB);
  });

  it('takes the free memory on Windows and leaves macOS unknown', () => {
    const host = { physical: 16 * GIB, free: 6 * GIB, read: () => undefined };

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
  it('measures once for the run', () => {
    let measured = 0;
    function measure(): undefined {
      measured += 1;
      return undefined;
    }

    expect(runMemoryMegabytes(measure)).toBe(runMemoryMegabytes(measure));
    expect(measured).toBe(1);
  });
});

describe('the run memory handed to children', () => {
  const total = 16 * GIB;
  const whole = admissionMemoryMegabytes(total);

  it('is kept as handed down, within what this machine could plan', () => {
    const here = admissionMemoryMegabytes();
    const half = Math.floor(here / 2);
    const handed = (value: number) =>
      runMemoryMegabytes(() => GIB, { NITPICKER_RUN_MEMORY_MB: String(value) });

    expect(handed(half + 1)).toBe(half + 1);
    expect(handed(1)).toBe(half);
    expect(handed(here * 2)).toBe(here);
  });

  it('is measured when nothing was handed down', () => {
    expect(runMemoryEnvironment({}, () => undefined)).toEqual({
      NITPICKER_RUN_MEMORY_MB: String(admissionMemoryMegabytes()),
    });
  });

  it('gives the share of the machine, between half and all of it', () => {
    const share = (handed: number) =>
      runMemoryShare({ NITPICKER_RUN_MEMORY_MB: String(handed) }, total);

    expect(runMemoryShare({}, total)).toBe(1);
    expect(share(whole * 2)).toBe(1);
    expect(share(1)).toBeCloseTo(0.5);
    expect(plannedMemory({ NITPICKER_RUN_MEMORY_MB: '1' }, total)).toBe(total / 2);
  });
});

describe('serverLeaseCap', () => {
  it('is half of the ledger, raised to the compiler floor within half of the whole', () => {
    expect(serverLeaseCap(2560, 7372, 7372)).toBe(3686);
    expect(serverLeaseCap(2560, 3686, 7372)).toBe(2560);
    expect(serverLeaseCap(6000, 3686, 7372)).toBe(3686);
  });
});
