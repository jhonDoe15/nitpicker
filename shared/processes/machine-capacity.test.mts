import { describe, expect, it } from 'vitest';
import {
  PROJECT_CORES_ENVIRONMENT,
  machineMemory,
  resolveMaxParallel,
} from './machine-capacity.mts';

const GIB = 1024 ** 3;

describe('machineMemory', () => {
  it('takes the container limit when it is below the machine memory', () => {
    expect(machineMemory(4 * GIB, 16 * GIB)).toBe(4 * GIB);
  });

  it('takes the machine memory when there is no container limit', () => {
    expect(machineMemory(0, 16 * GIB)).toBe(16 * GIB);
  });

  it('takes the machine memory when the limit is above it', () => {
    expect(machineMemory(64 * GIB, 16 * GIB)).toBe(16 * GIB);
  });
});

describe('resolveMaxParallel', () => {
  it('gives a package that runs beside others its share of the cores', () => {
    const shared = [16, 2].map((cores) => resolveMaxParallel(PROJECT_CORES_ENVIRONMENT, cores));

    expect(shared).toEqual([4, 2]);
  });

  it('puts the limit the user set above the share', () => {
    expect(
      resolveMaxParallel({ ...PROJECT_CORES_ENVIRONMENT, NITPICKER_MAX_PARALLEL: '6' }, 16),
    ).toBe(6);
  });
});
