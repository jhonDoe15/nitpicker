import { describe, expect, it } from 'vitest';
import { parseSource } from '../max-value-sums/source/source-file.mts';
import { caseLookupRule, findCaseLookups } from './case-lookups.mts';

function found(body: string) {
  const text =
    `class Names {\n  boolean use(java.util.Set<String> other, String key) {\n` +
    `${body}\n  }\n}\n`;
  return findCaseLookups(parseSource(text, { file: 'Names.java', kotlin: false })).map(
    ({ kind }) => kind,
  );
}

describe('a normalized key looked up in a collection of unknown contents', () => {
  it('is not reported for a collection that a call returns', () => {
    expect(found('return names().contains(key.toLowerCase());')).toEqual([]);
  });

  it('is not reported for a collection that is another value', () => {
    expect(
      found('java.util.Set<String> names = other; return names.contains(key.toLowerCase());'),
    ).toEqual([]);
  });
});

describe('a raw key looked up after calls that do not fill the collection', () => {
  it('ignores a fill call without an argument', () => {
    expect(found('other.add(); return other.contains(key);')).toEqual([]);
  });
});

describe('the advice for a lookup', () => {
  it('names the Kotlin form for stored values and both sides for a raw key', () => {
    const item = { line: 1, symbol: 'contains', key: 'k', collection: 'names', casing: 'lower' };
    expect(caseLookupRule.message({ ...item, kind: 'original' }, true)).toBe(
      'The key is lower-cased but `names` holds values in their original case, so any value ' +
        'that is not already lower-case never matches. Normalize both sides where the ' +
        'collection is built (`value.lowercase()`), use a case-insensitive collection, or ' +
        'compare with `equalsIgnoreCase`.',
    );
    expect(caseLookupRule.message({ ...item, kind: 'raw', name: 'id' }, false)).toBe(
      '`names` is filled with the lower-cased `id` but looked up with `id` as written, so a ' +
        'value with other capitals misses. Normalize the key on both sides.',
    );
  });
});

describe('a collection declared from another value', () => {
  it('is not reported when no call follows the declaration', () => {
    const text =
      'class Names {\n  boolean use(String key) { return names.contains(key.toLowerCase()); }\n' +
      '  java.util.Set<String> names = OTHER;\n}\n';

    expect(findCaseLookups(parseSource(text, { file: 'Names.java', kotlin: false }))).toEqual([]);
  });
});
