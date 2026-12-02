import { constants } from 'node:os';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { gitLines } from './git-listing.mts';
import { temporaryRepositories } from '../test-support/temporary-repositories.mts';

const repository = temporaryRepositories('nitpicker-git-listing-');
const TIMEOUT_MS = 30_000;
const NOT_A_REPOSITORY = 128;
const ENOENT = -constants.errno.ENOENT;

describe('gitLines', () => {
  it('throws the failure to start git in a folder that does not exist', () => {
    const missing = path.join(repository({}), 'missing');

    const notStarted = Object.assign(new Error('spawnSync git ENOENT'), {
      errno: ENOENT,
      code: 'ENOENT',
      syscall: 'spawnSync git',
      path: 'git',
      spawnargs: ['status'],
    });

    expect(() => gitLines(['status'], { cwd: missing, timeoutMs: TIMEOUT_MS })).toThrow(notStarted);
  });

  it('throws when git exits with a failure', () => {
    const outside = repository({});

    expect(() =>
      gitLines(['ls-files'], {
        cwd: outside,
        timeoutMs: TIMEOUT_MS,
        environment: { ...process.env, GIT_CEILING_DIRECTORIES: path.dirname(outside) },
      }),
    ).toThrow(new Error(`git ls-files exited with ${String(NOT_A_REPOSITORY)}`));
  });
});
