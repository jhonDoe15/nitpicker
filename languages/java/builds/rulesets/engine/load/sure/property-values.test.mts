import { describe, expect, it } from 'vitest';
import { isSurePattern, isSureValue } from './property-values.mts';

describe('patterns Java surely compiles', () => {
  it.each([
    ...['', '.*', '[a-z][a-zA-Z0-9]*', '^(ignored|expected)$', '^(?:.*\\.)?Test[^\\.]*$'],
    ...[
      '(a(b|c)+)?',
      'a*+b??',
      '\\Q/a.b(/\\E.*',
      '\\Qab\\E*',
      '[\\(\\)]',
      '.*/generated/.*',
      '\\w+\\s\\bx',
      '()',
      '\\(a\\)',
      'a{2}b{2,}+c{0,9}',
    ],
  ])('include %s', (pattern) => {
    expect(isSurePattern(pattern)).toBe(true);
  });

  it.each([
    ...['(', 'a)', '*', '(*a)', 'a|*b', '^*', 'a**', '[', '[]', '[z-a]', '[a-', 'a{2', 'a{3,2}'],
    ...[
      '\\',
      '\\p',
      '\\8',
      '\\é',
      '(?i)a',
      '(?<n>a)',
      '\\Qa',
      '\\\\Qa(\\E',
      '\\(a)',
      '[a&&b]',
      'a\n',
    ],
  ])('leave %j to PMD', (pattern) => {
    expect(isSurePattern(pattern)).toBe(false);
  });
});

describe('patterns too large for Java to compile for sure', () => {
  it('are left to PMD', () => {
    expect(isSurePattern('a'.repeat(1000))).toBe(true);
    expect(isSurePattern('a'.repeat(1001))).toBe(false);
    expect(isSurePattern(`${'('.repeat(10)}a${')'.repeat(10)}`)).toBe(true);
    expect(isSurePattern(`${'('.repeat(11)}a${')'.repeat(11)}`)).toBe(false);
  });
});

describe('values PMD surely accepts for a property', () => {
  it.each([
    ['any', 'a, b('],
    ['pattern', '[a-z]+'],
    ['1..100', '1'],
    ['1..100', '100'],
    ['1..100', '\n 20\n'],
    ['0..2147483647', '0'],
    ['Ignored|Required', 'Required'],
  ])('of kind %s include %s', (kind, value) => {
    expect(isSureValue(kind, value)).toBe(true);
  });

  it.each([
    ['any', ' '],
    ['pattern', '['],
    ['1..100', '0'],
    ['1..100', '101'],
    ['1..100', '-5'],
    ['1..100', 'many'],
    ['Ignored|Required', 'required'],
    ['Ignored|Required', 'Ignored|Required'],
  ])('of kind %s leave %j to PMD', (kind, value) => {
    expect(isSureValue(kind, value)).toBe(false);
  });
});
