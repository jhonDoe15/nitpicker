import type * as Os from 'node:os';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { affordableHosts } from './host-session.mts';

vi.mock('node:os', async (importOriginal) => {
  const actual = await importOriginal<typeof Os>();
  return { ...actual, totalmem: () => 1024 ** 3 };
});

afterEach(() => {
  vi.unstubAllEnvs();
});

describe('affordableHosts on a small machine', () => {
  it('keeps no tool JVM idle and says why', () => {
    vi.stubEnv('NITPICKER_NO_TOOL_HOSTS', undefined);
    const write = vi.fn();

    expect(affordableHosts({ write })).toBeUndefined();
    expect(write).toHaveBeenCalledWith(expect.stringContaining('too little memory'));
  });
});
