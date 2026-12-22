import { describe, expect, it } from 'vitest';
import { diskHint } from './disk-hint.mts';

function systemError(message: string, extra: Record<string, string> = {}): Error {
  return Object.assign(new Error(message), extra);
}

describe('diskHint', () => {
  it('names the target of a copy onto a full disk', () => {
    const error = systemError('ENOSPC: no space left on device, copyfile', {
      path: '/repo/.git/index',
      dest: '/tmp/x/index',
    });

    expect(diskHint(error)).toContain('No space is left for /tmp/x/index.');
  });

  it('explains a read-only file system', () => {
    const error = systemError('EROFS: read-only file system, open', { path: '/repo/.git/lock' });

    expect(diskHint(error)).toContain('/repo/.git/lock is on a read-only file system.');
  });

  it('explains a missing permission', () => {
    const error = systemError('EACCES: permission denied, mkdir', { path: '/repo/reports' });

    expect(diskHint(error)).toContain('This user may not use /repo/reports.');
  });

  it('reads the message of a tool and the cause of a wrapping error', () => {
    const cause = new Error('git worktree failed: fatal: No space left on device');

    expect(diskHint(new Error('The run failed', { cause }))).toContain(
      'No space is left for the checkout or TMPDIR.',
    );
  });

  it('says nothing about other failures', () => {
    expect(diskHint(new Error('boom'))).toBe(undefined);
    expect(diskHint('boom')).toBe(undefined);
  });
});
