import type * as Fs from 'node:fs';
import { readdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { describe, expect, it, vi } from 'vitest';
import { openGradleHosts } from './gradle-hosts.mts';

vi.mock('node:fs', async (importOriginal) => {
  const actual = await importOriginal<typeof Fs>();
  return {
    ...actual,
    writeFileSync: () => {
      throw new Error('no space left on device');
    },
  };
});

describe('openGradleHosts on a full disk', () => {
  it('removes the directory it made and runs the build without hosts', () => {
    const before = readdirSync(tmpdir()).filter((name) => name.startsWith('nitpicker-hosts-'));
    const write = vi.fn();

    const hosts = openGradleHosts({ timeoutMs: 0, warn: { write } });

    expect(hosts.arguments).toEqual([]);
    expect(write).toHaveBeenCalledWith(expect.stringContaining('no space left on device'));
    expect(readdirSync(tmpdir()).filter((name) => name.startsWith('nitpicker-hosts-'))).toEqual(
      before,
    );
  });
});
