import { describe, expect, it } from 'vitest';
import { isPresetId, presetTitle } from './presets.mts';

describe('presetTitle', () => {
  it.each([
    ['typescript', 'TypeScript'],
    ['java', 'Java'],
    ['cobol', 'cobol'],
    ['', ''],
  ])('titles %s as %s', (preset, title) => {
    expect(presetTitle(preset)).toBe(title);
  });
});

describe('isPresetId', () => {
  it.each([
    ['rust', true],
    ['cobol', false],
    [undefined, false],
  ])('answers %s with %s', (value, expected) => {
    expect(isPresetId(value)).toBe(expected);
  });
});
