import { describe, expect, it } from 'vitest';
import { RULES } from '../../policy.mts';
import { sharedCheckEntries } from './check-entries.mts';
import { QUALITY_NOTES } from './quality-notes.mts';
import { SIZE_NOTES } from './size-notes.mts';
import { STRUCTURE_NOTES } from './structure-notes.mts';
import { DESIGN_NOTES } from './design/design-notes.mts';

describe('the texts the rule reference writes for the shared checks', () => {
  it('name only rules of the shared check catalog', () => {
    const ids = new Set(RULES.map(({ id }) => id));
    const notes = [SIZE_NOTES, QUALITY_NOTES, STRUCTURE_NOTES, DESIGN_NOTES].flatMap(Object.keys);

    expect(notes.filter((id) => !ids.has(id))).toEqual([]);
  });
});

describe('sharedCheckEntries', () => {
  it('writes one entry for every rule of the shared check catalog', () => {
    expect(sharedCheckEntries().map(({ rule }) => rule)).toEqual(RULES.map(({ id }) => id));
  });
});
