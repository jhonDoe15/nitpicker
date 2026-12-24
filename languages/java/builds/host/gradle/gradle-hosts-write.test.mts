import type * as Fs from 'node:fs';
import { mkdtempSync, readdirSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { describe, expect, it, onTestFinished, vi } from 'vitest';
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
    const temporary = mkdtempSync(path.join(tmpdir(), 'gradle-hosts-write-'));
    vi.stubEnv('TMPDIR', temporary);
    onTestFinished(() => {
      vi.unstubAllEnvs();
      rmSync(temporary, { recursive: true, force: true });
    });
    const write = vi.fn();

    const hosts = openGradleHosts({ timeoutMs: 0, warn: { write } });

    expect(hosts.arguments).toEqual([]);
    expect(write).toHaveBeenCalledWith(expect.stringContaining('no space left on device'));
    expect(readdirSync(temporary)).toEqual([]);
  });
});
