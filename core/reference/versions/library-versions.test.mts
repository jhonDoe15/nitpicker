import { describe, expect, it } from 'vitest';
import { unknownRuleProblems, withLibraryVersions } from './library-versions.mts';

describe('the library versions in the rule reference', () => {
  it('adds the range a rule depends on', () => {
    const entry = { id: 'eslint/nitpicker/no-multiple-collection-joins' };

    expect(withLibraryVersions(entry)).toEqual({
      ...entry,
      versions:
        '`@mikro-orm/core` `>=6.0.0 <7.0.0`: a find without a strategy joins every populated collection into one query (5 and 7 load each collection in its own query).',
    });
  });

  it('leaves a rule alone that depends on no version', () => {
    const entry = { id: 'eslint/no-var' };

    expect(withLibraryVersions(entry)).toBe(entry);
  });

  it('names a rule of the table that does not exist', () => {
    expect(unknownRuleProblems([{ id: 'eslint/a' }], ['eslint/a', 'eslint/b'])).toEqual([
      'shared/library-behaviours/behaviours.json names the unknown rule eslint/b',
    ]);
  });
});
