import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { isSureXPath } from './sure-xpath.mts';

const QUERIES: readonly string[] = JSON.parse(
  readFileSync(new URL('./sure-queries.json', import.meta.url), 'utf8'),
);
const VARIABLES = new Map([
  ['text', 's'],
  ['limit', '0'],
  ['isOn', 'b'],
]);

it('ends on a token it does not know, whatever the properties are called', () => {
  expect(isSureXPath('//A[#]', new Map([['undefined', 's']]))).toBe(false);
});

describe('queries PMD surely compiles', () => {
  it.each(QUERIES)('include %s', (query) => {
    expect(isSureXPath(query, VARIABLES)).toBe(true);
  });

  it.each([
    ['nothing', ''],
    ['an open bracket', '//A['],
    ['a closing bracket', '//A]'],
    ['an empty predicate', '//A[]'],
    ['an unknown function', '//A[foo()]'],
    ['a function PMD checks while it loads', "//A[pmd-java:nodeIs('B')]"],
    ['a wrong argument', "//A[contains('a', @B)]"],
    ['a missing argument', '//A[not()]'],
    ['an unknown variable', '//A[$other]'],
    ['a stray dollar', '//A[$]'],
    ['a text as a condition', "//A['b']"],
    ['two texts compared', "//A['b' = 'b']"],
    ['a text beside a number', "//A['b' = 1]"],
    ['a chain of comparisons', '//A[@B = 1 = 2]'],
    ['a step below an attribute', '//A[@B/C]'],
    ['an attribute as the result', '//A/@B'],
    ['a number as the result', '1'],
    ['a quote inside a text', "//A[@B = 'it''s']"],
    ['an open text', "//A[@B = 'b]"],
    ['an open comment', '//A (: b'],
    ['a pattern beyond the simple ones', "//A[matches(@B, '(?i)b')]"],
    ['an expression', '//A[some $b in B satisfies $b]'],
    ['an attribute without a slash', '//A[B@C]'],
    ['another blank', '//A[\u00A0@B]'],
    ['any step after two slashes', '//. | //.'],
    ['a path from the root inside brackets', 'preceding::A[0]/(//B)'],
    ['an attribute from the root', '//A[//@B = 1]'],
    ['a path that takes PMD long', `//A${'/B'.repeat(10)}`],
    ['very many parts', `//A${'[B]'.repeat(200)}`],
    ['very deep brackets', `//A${'[B'.repeat(31)}${']'.repeat(31)}`],
    ['a very long query', `//A${' '.repeat(5000)}`],
  ])('leave %s to PMD', (_, query) => {
    expect(isSureXPath(query, VARIABLES)).toBe(false);
  });
});
