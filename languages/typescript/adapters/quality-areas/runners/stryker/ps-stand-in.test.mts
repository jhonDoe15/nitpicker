import { spawn, spawnSync } from 'node:child_process';
import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { listsChildProcesses, standInFolder, withProcessListing } from './ps-stand-in.mts';

function childrenOf(parent: number): { status: number | null; pids: string[] } {
  const file = path.join(standInFolder(), 'ps');
  const run = spawnSync(file, ['-o', 'pid', '--no-headers', '--ppid', String(parent)], {
    encoding: 'utf8',
    timeout: 10_000,
  });
  return { status: run.status, pids: run.stdout.split('\n').filter((line) => line !== '') };
}

describe.skipIf(process.platform !== 'linux')('the ps stand-in', () => {
  it('lists the child processes of a parent', async () => {
    const child = spawn('sleep', ['60']);
    try {
      await new Promise((resolve) => child.once('spawn', resolve));

      expect(childrenOf(process.pid).pids).toContain(String(child.pid));
    } finally {
      child.kill('SIGKILL');
    }
  });

  it('exits 1 for a process without children, as ps does', () => {
    expect(childrenOf(2 ** 30)).toEqual({ status: 1, pids: [] });
  });

  it('hands any other request to the ps further along the PATH', () => {
    const folder = standInFolder();
    const real = standInFolder();
    writeFileSync(path.join(real, 'ps'), '#!/bin/sh\necho real "$@"\n');

    const run = spawnSync('ps', ['aux'], {
      encoding: 'utf8',
      timeout: 10_000,
      env: { PATH: [folder, real].join(path.delimiter) },
    });

    expect(run.stdout).toBe('real aux\n');
  });

  it('is recognised as listing child processes, unlike a command that is missing', () => {
    expect(listsChildProcesses(path.join(standInFolder(), 'ps'))).toBe(true);
    expect(listsChildProcesses('/nonexistent/ps')).toBe(false);
  });
});

describe('the environment of a run that needs ps', () => {
  it('is left as it is where ps works or the system is not Linux', () => {
    const environment = { PATH: '/bin', ABSENT: undefined };

    expect(withProcessListing(environment, { platform: 'linux', listed: () => true })).toEqual({
      PATH: '/bin',
    });
    expect(withProcessListing(environment, { platform: 'darwin', listed: () => false })).toEqual({
      PATH: '/bin',
    });
  });

  it('gets the stand-in in front of the PATH where ps does not work', () => {
    const { PATH } = withProcessListing(
      { PATH: '/bin' },
      { platform: 'linux', listed: () => false },
    );

    expect(PATH).toMatch(/^[^:]+nitpicker-ps-[^:]+:\/bin$/u);
  });
});

describe('the environment of a run without a PATH', () => {
  it('searches nothing behind the stand-in, and asks for ps only on Linux', () => {
    const { PATH } = withProcessListing({}, { platform: 'linux', listed: () => false });

    expect(PATH).toMatch(/^[^:]+nitpicker-ps-[^:]+:$/u);
    expect(withProcessListing({ A: '1' }, { platform: 'darwin' })).toEqual({ A: '1' });
  });
});

describe.skipIf(!listsChildProcesses('ps'))('the environment where ps lists children', () => {
  it('is asked of ps and left as it is', () => {
    expect(withProcessListing({ PATH: '/bin' }, { platform: 'linux' })).toEqual({ PATH: '/bin' });
  });
});
