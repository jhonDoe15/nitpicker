import type * as Fs from 'node:fs';
import { spawn } from 'node:child_process';
import { afterEach, describe, expect, it, onTestFinished, vi } from 'vitest';
import { HOST_MAIN_CLASS } from './host-config.mts';
import { isHostProcess } from './host-files.mts';

vi.mock('node:fs', async (importOriginal) => {
  const actual = await importOriginal<typeof Fs>();
  return {
    ...actual,
    readFileSync: () => {
      throw new Error('this system has no /proc');
    },
  };
});

afterEach(() => {
  vi.unstubAllEnvs();
});

describe('isHostProcess without /proc', () => {
  it('knows no host when there is no ps either', () => {
    const host = spawn('sh', ['-c', 'read _', HOST_MAIN_CLASS], {
      stdio: ['pipe', 'ignore', 'ignore'],
    });
    onTestFinished(() => {
      host.kill('SIGKILL');
    });
    vi.stubEnv('PATH', '');

    expect(isHostProcess(host.pid)).toBe(false);
  });

  it('reads the command line from ps instead', async () => {
    const host = spawn('sh', ['-c', 'read _', HOST_MAIN_CLASS], {
      stdio: ['pipe', 'ignore', 'ignore'],
    });
    try {
      await vi.waitFor(
        () => {
          expect(isHostProcess(host.pid)).toBe(true);
        },
        { timeout: 10_000 },
      );

      expect(isHostProcess(process.pid)).toBe(false);
    } finally {
      host.kill('SIGKILL');
    }
  });
});
