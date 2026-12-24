import { describe, expect, it } from 'vitest';
import { helperName } from '../../test-placement/no-test-helpers-in-source.mts';

describe('helperName', () => {
  it.each([
    ['src/testing/clock.ts', 'testing/'],
    ['src\\fixtures\\user.ts', 'fixtures/'],
    ['src/clock.test-utils.ts', 'clock.test-utils.ts'],
    ['src/clock.ts', undefined],
    ['', undefined],
  ])('judges %s', (file, name) => {
    expect(helperName(file, { colocated: false })).toBe(name);
  });
});
