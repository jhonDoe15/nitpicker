import { describe, expect, it, vi } from 'vitest';
import { once } from './memoized.mts';

describe('once', () => {
  it('computes on the first call and gives that value again', () => {
    const make = vi.fn(() => ({ answer: 1 }));
    const value = once(make);

    expect(make).not.toHaveBeenCalled();
    expect(value()).toBe(value());
    expect(make).toHaveBeenCalledTimes(1);
  });

  it('gives the first failure again instead of trying a second time', () => {
    const make = vi.fn(() => {
      throw new Error('gone');
    });
    const value = once(make);

    expect(value).toThrow('gone');
    expect(value).toThrow('gone');
    expect(make).toHaveBeenCalledTimes(1);
  });
});
