import { afterEach, describe, expect, it, vi } from 'vitest';
import { runningLibc } from './libc.mts';

describe('runningLibc', () => {
  afterEach(() => {
    vi.restoreAllMocks();
  });

  it.each([
    [{ glibcVersionRuntime: '2.39' }, 'glibc'],
    [{}, 'other'],
  ])('reads %o as %s', (header, libc) => {
    vi.spyOn(process.report, 'getReport').mockReturnValue({ header });

    expect(runningLibc()).toBe(libc);
  });
});
