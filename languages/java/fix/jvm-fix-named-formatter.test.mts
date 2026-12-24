import { describe, expect, it } from 'vitest';
import { fakeJvmTools } from './test-support/fake-jvm-tools.mts';
import { GRADLE, JAVA, KT, fix, read, topic } from './test-support/jvm-fix-harness.mts';
import { fieldOf } from '../../../shared/values/readers.mts';
import { loadLanguages } from '../../../core/languages/language-table.mts';

await loadLanguages(['java']);

const JAVA_FILE = `${JAVA}/New.java`;
const KOTLIN_FILE = `${KT}/New.kt`;
const GOOGLE_RULE = 'google-java-format/format';

async function fixedFiles(
  rule: string,
  { config = { preset: 'java' }, conventions = {} }: { config?: object; conventions?: object } = {},
) {
  const repository = topic(
    { ...GRADLE, [`${JAVA}/Old.java`]: 'class  Old {}\n' },
    { [JAVA_FILE]: 'class  New {}\n', [KOTLIN_FILE]: 'class  New\n' },
  );
  const { fixedFiles: files } = await fix(repository, fakeJvmTools(), {
    config,
    headPolicy: { conventions },
    selectedRules: [rule],
  });
  expect(read(repository, `${JAVA}/Old.java`)).toBe('class  Old {}\n');
  return files;
}

describe('--fix --rule with the rule of a JVM formatter', () => {
  it('formats the changed Java files when the formatter of the project is named', async () => {
    expect(await fixedFiles(GOOGLE_RULE)).toEqual([JAVA_FILE]);
  });

  it('names the AOSP style by the rule its findings carry', async () => {
    const conventions = { 'java.formatter': 'aosp' };

    expect(await fixedFiles(GOOGLE_RULE, { conventions })).toEqual([JAVA_FILE]);
  });

  it('formats nothing when another formatter or another rule is named', async () => {
    expect(await fixedFiles('palantir-java-format/format')).toEqual([]);
    expect(await fixedFiles('checkstyle/UpperEll')).toEqual([]);
  });

  it('formats only the Kotlin files for ktfmt, and nothing for a ktlint rule', async () => {
    const ktfmt = { preset: 'kotlin', kotlin: { formatter: 'ktfmt' } };
    const ktlint = { preset: 'kotlin', kotlin: { formatter: 'ktlint' } };

    expect(await fixedFiles('ktfmt/format', { config: ktfmt })).toEqual([KOTLIN_FILE]);
    expect(await fixedFiles('ktfmt/format', { config: ktlint })).toEqual([]);
    expect(await fixedFiles('ktlint/ktlint.standard:indent', { config: ktlint })).toEqual([]);
  });

  it('reports Kotlin settings it cannot read as a tool error', async () => {
    const repository = topic(GRADLE, { [KOTLIN_FILE]: 'class  New\n' });
    const kotlin = { formatter: 'ktfmt', detektConfig: 'missing.yml' };

    const result = await fix(repository, fakeJvmTools(), {
      config: { preset: 'kotlin', kotlin },
      selectedRules: ['ktfmt/format'],
    });

    expect(result.fixedFiles).toEqual([]);
    expect(result.toolErrors.map((error) => fieldOf(error, 'tool'))).toEqual(['kotlin-format-fix']);
  });
});
