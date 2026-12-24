import { describe, expect, it } from 'vitest';
import { required } from './required.mts';

describe('required', () => {
  it('hands on a value and names a missing one', () => {
    expect(required(0, 'count')).toBe(0);
    expect(() => required<number>(undefined, 'count')).toThrow(new TypeError('Missing count'));
  });
});
