import { describe, expect, it } from 'vitest';
import { NOT_FINISHED, startEngine } from '../../engine/engine-run.mts';

const DEADLINE_MS = 60_000;

describe('a background engine helper that dies', () => {
  it('ends the wait long before the deadline', () => {
    const wait = startEngine(['-e', ''], {
      binary: process.execPath,
      environment: { ...process.env, NODE_OPTIONS: '--require=/no-such-nitpicker-preload' },
      timeoutMs: DEADLINE_MS,
    });
    const started = performance.now();

    expect(wait()).toEqual({ status: undefined, stdout: '', stderr: NOT_FINISHED });
    expect(performance.now() - started).toBeLessThan(DEADLINE_MS / 3);
  });
});
