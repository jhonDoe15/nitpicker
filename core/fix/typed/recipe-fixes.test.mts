import { describe, expect, it } from 'vitest';
import { recipeFixesOf } from './recipe-fixes.mts';

describe('recipeFixesOf', () => {
  it('refuses a fix without a finding', () => {
    expect(() => recipeFixesOf([{ edits: [] }])).toThrow(
      'A recipe helper returned a fix without a finding or with an unknown edit',
    );
  });
});
