import { describe, expect, it } from 'vitest';
import { writeFiles } from '../../../../../core/diff/git/test-support/fixture-files.mts';
import { useGitFixtures } from '../../../../../core/diff/git/test-support/git-repository.mts';
import { readCopiedConstantFindings } from './copied-constants.mts';
import { tokenValue } from './jvm-values.mts';

const { temporaryRoot } = useGitFixtures();
const PROJECT = {
  qualifier: '',
  sourceRoots: ['src/main/java'],
  testSourceRoots: ['src/test/java'],
  kotlinSourceRoots: ['src/main/kotlin'],
  kotlinTestSourceRoots: ['src/test/kotlin'],
};

function value(text: string, { negated = false, kotlin = false } = {}) {
  return tokenValue(text, { negated, kotlin })?.value;
}

function found(files: Readonly<Record<string, string>>) {
  const root = temporaryRoot('nitpicker-jvm-values-');
  writeFiles(root, files);
  return readCopiedConstantFindings(root, { projects: [PROJECT], kotlin: true }).map(
    ({ location, symbol }) => `${String(location.line)} ${symbol}`,
  );
}

describe('the value of a literal', () => {
  it('reads hexadecimal, binary, octal and suffixed numbers', () => {
    expect(value('0x1F')).toBe(31);
    expect(value('0b101L')).toBe(5);
    expect(value('017L')).toBe(15);
    expect(value('017', { kotlin: true })).toBe(17);
    expect(value('1_000.5', { negated: true })).toBeCloseTo(-1000.5);
  });

  it('has none for a name, a malformed number or a negated or templated string', () => {
    expect([
      value('limit'),
      value('0x'),
      value('"eu"', { negated: true }),
      value('"$region"', { kotlin: true }),
      value('"$region"'),
    ]).toStrictEqual([undefined, undefined, undefined, undefined, '$region']);
  });
});

const LIMITS = 'package shop\nconst val MAX_ITEMS = 50\n';

describe('a top-level Kotlin constant', () => {
  const body = 'fill(MAX_ITEMS)\n    check(size() == 50)';

  it('is reported when a Kotlin test that uses it copies its number', () => {
    expect(
      found({
        'src/main/kotlin/shop/Limits.kt': LIMITS,
        'src/test/kotlin/shop/LimitsTest.kt': `package shop\nclass LimitsTest {\n  fun caps() {\n    ${body}\n  }\n}\n`,
      }),
    ).toEqual(['5 MAX_ITEMS']);
  });

  it('leaves the number alone in a test that never names it', () => {
    expect(
      found({
        'src/main/kotlin/shop/Limits.kt': LIMITS,
        'src/test/kotlin/shop/LimitsTest.kt':
          'package shop\nclass LimitsTest {\n  fun caps() {\n    check(size() == 50)\n  }\n}\n',
      }),
    ).toEqual([]);
  });

  it('is not visible to a Java test by its bare name', () => {
    expect(
      found({
        'src/main/kotlin/shop/Limits.kt': LIMITS,
        'src/test/java/shop/LimitsTest.java': [
          'package shop;',
          'class LimitsTest {',
          '  void caps() {',
          `    ${body};`,
          '  }',
          '}',
          '',
        ].join('\n'),
      }),
    ).toEqual([]);
  });
});

describe('an annotation without arguments', () => {
  it('leaves the literal after it to be judged', () => {
    expect(
      found({
        'src/main/java/shop/Limits.java':
          'package shop;\nclass Limits {\n  static final int MAX_ITEMS = 50;\n}\n',
        'src/test/java/shop/LimitsTest.java':
          'package shop;\nclass LimitsTest {\n  Limits limits;\n  @Deprecated int expected = 50;\n}\n',
      }),
    ).toEqual(['4 Limits.MAX_ITEMS']);
  });
});
