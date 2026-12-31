import { describe, expect, it } from 'vitest';
import { writeFiles } from '../../../../../core/diff/git/test-support/fixture-files.mts';
import { useGitFixtures } from '../../../../../core/diff/git/test-support/git-repository.mts';
import { readCopiedConstantFindings } from './copied-constants.mts';

const { temporaryRoot } = useGitFixtures();
const PROJECT = {
  qualifier: '',
  sourceRoots: ['src/main/java'],
  testSourceRoots: ['src/test/java'],
  kotlinSourceRoots: ['src/main/kotlin'],
  kotlinTestSourceRoots: ['src/test/kotlin'],
};

function found(files: Readonly<Record<string, string>>) {
  const root = temporaryRoot('nitpicker-jvm-values-');
  writeFiles(root, files);
  return readCopiedConstantFindings(root, { projects: [PROJECT], kotlin: true }).map(
    ({ location, symbol }) => `${String(location.line)} ${symbol}`,
  );
}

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
