import { describe, expect, it } from 'vitest';
import { wrappedCall } from '../../../languages/java/conventions/measures/test-support/wrapped-call.mts';
import {
  CHECKSTYLE_PATH,
  GOOGLE_CODE,
  GOOGLE_OPTIONS,
  HEADER,
  PALANTIR_CODE,
  javaFiles,
  useJavaStyleFixtures,
} from '../test-support/java-style-fixtures.mts';
import type { Files } from '../test-support/java-style-fixtures.mts';
import { loadAllLanguages } from '../../languages/language-table.mts';

await loadAllLanguages();

const { follow } = useJavaStyleFixtures();

describe('evidence for the formatter', () => {
  const LONG_STATEMENTS = [
    'class A {',
    '    void run() {',
    `        int first = ${'a + '.repeat(22)}b;`,
    `        int second = ${'c + '.repeat(22)}d;`,
    '    }',
    '}',
    '',
  ].join('\n');
  const SHORT = 'class A {\n    void run() {\n        run();\n    }\n}\n';
  const NONE_CODE = wrappedCall({ step: 2, last: 105 });
  const WIDE_CODE = wrappedCall({ step: 4, last: 120 });
  const AOSP_CODE = wrappedCall({ step: 4, last: 77 });
  const NEEDS = 'a formatter needs 75% of at least 10';
  const PIN_FORMATTER = 'pin "conventions.java.formatter" to "google" or "palantir" to check one';
  const unclear = (tally: string) =>
    `  Java formatter: no Java formatter runs (from the Java files: no formatter is declared and the vote is not clear (${tally}; ${NEEDS}); ${PIN_FORMATTER})\n`;
  const filesOf = (groups: Readonly<Record<string, readonly [string, number]>>): Files =>
    Object.fromEntries(
      Object.entries(groups).flatMap(([folder, [code, count]]) =>
        Array.from({ length: count }, (_, index) => [
          `src/main/java/${folder}/C${String(index)}.java`,
          code,
        ]),
      ),
    );
  const split = filesOf({ p: [PALANTIR_CODE, 4], n: [NONE_CODE, 3], g: [GOOGLE_CODE, 3] });

  it('runs no formatter when no file votes, and says how to pin one', () => {
    expect(follow({ preset: 'java' }, javaFiles(LONG_STATEMENTS))).toEqual({
      conventions: { 'java.formatter': 'none', 'java.indentation': '4', 'java.lineLength': '120' },
      printed:
        HEADER +
        unclear('no file votes') +
        '  Java indentation: 4 spaces (used by 10 of 10 measured files)\n' +
        '  Java line length: 120 columns (used by 10 of 10 measured files)\n',
    });
  });

  it('runs no formatter on a split vote, and follows a clear one', () => {
    expect(follow({ preset: 'java' }, split)).toEqual({
      conventions: { 'java.formatter': 'none', 'java.lineLength': '120' },
      printed:
        HEADER +
        unclear('palantir 4, google 3, none 3 of 10 voting files') +
        '  Java line length: 120 columns (used by 7 of 10 measured files)\n',
    });
    expect(
      follow({ preset: 'java' }, filesOf({ p: [PALANTIR_CODE, 9], n: [NONE_CODE, 1] })),
    ).toEqual({
      conventions: {
        'java.formatter': 'palantir',
        'java.indentation': '4',
        'java.lineLength': '120',
      },
      printed:
        HEADER +
        '  Java formatter: palantir-java-format, of 10 sampled Java files, 10 had wrapped code to vote on; its format check is dropped if most files fail it (used by 9 of 10 measured files)\n' +
        '  Java indentation: 4 spaces (from palantir-java-format)\n' +
        '  Java line length: 120 columns (from palantir-java-format)\n',
    });
  });

  it('needs ten voting files before it follows a measured formatter', () => {
    expect(follow({ preset: 'java' }, javaFiles(PALANTIR_CODE, 9)).conventions).toEqual({
      'java.formatter': 'none',
      'java.indentation': '4',
      'java.lineLength': '120',
    });
    expect(follow({ preset: 'java' }, javaFiles(PALANTIR_CODE, 10)).conventions).toEqual({
      'java.formatter': 'palantir',
      'java.indentation': '4',
      'java.lineLength': '120',
    });
  });

  it('keeps the measured width on an unclear vote instead of the 100 columns of google-java-format', () => {
    const files = filesOf({ w: [WIDE_CODE, 4], p: [PALANTIR_CODE, 3], g: [AOSP_CODE, 3] });

    expect(follow({ preset: 'java' }, files).conventions).toEqual({
      'java.formatter': 'none',
      'java.indentation': '4',
      'java.lineLength': '140',
    });
    expect(
      follow(
        { preset: 'java' },
        {
          'build.gradle': 'spotless { java { googleJavaFormat().aosp() } }',
          ...files,
        },
      ).conventions,
    ).toEqual({ 'java.formatterOptions': GOOGLE_OPTIONS, 'java.indentation': '4' });
  });

  it('limits lines at 120 when no formatter runs and no width is measured', () => {
    const files = javaFiles(SHORT);
    const atDefault =
      '  Java line length: 120 columns (from nitpicker\'s default with no formatter: no clear width in 10 measured files; pin "conventions.java.lineLength" to change it)\n';

    expect(follow({ preset: 'java' }, files)).toEqual({
      conventions: { 'java.formatter': 'none', 'java.indentation': '4', 'java.lineLength': '120' },
      printed:
        HEADER +
        unclear('no file votes') +
        '  Java indentation: 4 spaces (used by 10 of 10 measured files)\n' +
        atDefault,
    });
    expect(
      follow({ preset: 'java', conventions: { 'java.formatter': 'none' } }, files).conventions,
    ).toEqual({ 'java.formatter': 'none', 'java.indentation': '4', 'java.lineLength': '120' });
    expect(
      follow({ preset: 'java' }, { 'build.gradle': 'googleJavaFormat()', ...files }).conventions,
    ).toBeUndefined();
  });

  it('follows a pinned formatter or width on an unclear vote', () => {
    const pinned = (conventions: Record<string, string>) =>
      follow({ preset: 'java', conventions }, split).conventions;

    expect(pinned({ 'java.formatter': 'google' })).toBeUndefined();
    expect(pinned({ 'java.formatter': 'palantir' })).toEqual({
      'java.formatter': 'palantir',
      'java.indentation': '4',
      'java.lineLength': '120',
    });
    expect(pinned({ 'java.lineLength': '100' })).toEqual({ 'java.formatter': 'none' });
  });

  it('follows the listed Checkstyle width on an unclear vote', () => {
    const listed = { preset: 'java', tools: { checkstyle: { precedence: ['project'] } } };
    const checkstyle = `<module name="Checker"><module name="TreeWalker"><module name="LineLength"><property name="max" value="110"/></module></module></module>`;

    expect(follow(listed, { [CHECKSTYLE_PATH]: checkstyle, ...split }).conventions).toEqual({
      'java.formatter': 'none',
      'java.lineLength': '110',
    });
  });

  it('runs no formatter on an unclear vote in the Java files of a Kotlin project', () => {
    expect(follow({ preset: 'kotlin' }, split).conventions).toEqual({
      'java.formatter': 'none',
      'java.lineLength': '120',
    });
    expect(follow({ preset: 'kotlin' }, javaFiles(PALANTIR_CODE)).conventions).toEqual({
      'java.formatter': 'palantir',
      'java.indentation': '4',
      'java.lineLength': '120',
    });
  });

  it('needs ten width votes before a few long lines set the width without a formatter', () => {
    const files = {
      ...javaFiles(SHORT, 20),
      ...filesOf({ w: [WIDE_CODE, 4], p: [AOSP_CODE, 3] }),
    };

    expect(follow({ preset: 'java' }, files).conventions).toEqual({
      'java.formatter': 'none',
      'java.indentation': '4',
      'java.lineLength': '120',
    });
  });

  it('follows google-java-format (the default, so nothing prints) on 75% of the votes beside tab-indented files', () => {
    const tabs = 'class A {\n\tvoid run() {\n\t\trun();\n\t}\n}\n';
    const files = filesOf({ g: [GOOGLE_CODE, 12], t: [tabs, 2] });

    expect(follow({ preset: 'java' }, files)).toEqual({ conventions: undefined, printed: '' });
  });

  it('checks one of two formatters that the build files declare as often', () => {
    const declared = {
      'alpha/build.gradle': 'spotless { java { palantirJavaFormat() } }',
      'beta/build.gradle': 'spotless { java { googleJavaFormat() } }',
    };

    expect(
      follow(
        { preset: 'java' },
        { ...declared, ...filesOf({ p: [PALANTIR_CODE, 4], g: [GOOGLE_CODE, 6] }) },
      ).conventions,
    ).toEqual({ 'java.formatterOptions': GOOGLE_OPTIONS });
    expect(follow({ preset: 'java' }, { ...declared, ...split }).conventions).toEqual({
      'java.formatter': 'palantir',
      'java.formatterOptions': ['skipJavadocFormatting', 'skipReflowingLongStrings'],
      'java.indentation': '4',
      'java.lineLength': '120',
    });
  });

  it('reads a Maven plugin that runs google-java-format as a declared google (the default, so nothing prints)', () => {
    const pom = `<project><build><plugins><plugin><groupId>com.example.format</groupId><artifactId>git-code-format-maven-plugin</artifactId></plugin></plugins></build></project>`;

    expect(follow({ preset: 'java' }, { 'pom.xml': pom, ...split })).toEqual({
      conventions: undefined,
      printed: '',
    });
  });

  it('says that a pinned formatter version waits for a formatter on an unclear vote', () => {
    expect(
      follow({ preset: 'java', conventions: { 'java.formatterVersion': '1.22.0' } }, split).printed,
    ).toBe(
      HEADER +
        unclear('palantir 4, google 3, none 3 of 10 voting files').replace(
          ')\n',
          '; "conventions.java.formatterVersion" applies only once a formatter runs)\n',
        ) +
        '  Java line length: 120 columns (used by 7 of 10 measured files)\n',
    );
  });

  it('adds no width to a pinned none in a project without Java files', () => {
    expect(
      follow({ preset: 'java', conventions: { 'java.formatter': 'none' } }, { 'README.md': 'x' })
        .conventions,
    ).toEqual({ 'java.formatter': 'none' });
  });

  it('prints nothing for the formatter of a project without Java files', () => {
    expect(follow({ preset: 'java' }, { 'README.md': 'x' })).toEqual({
      conventions: undefined,
      printed: '',
    });
  });

  it('reads two spaces at 120 columns as no formatter', () => {
    expect(follow({ preset: 'java' }, javaFiles(NONE_CODE))).toEqual({
      conventions: { 'java.formatter': 'none', 'java.lineLength': '120' },
      printed:
        HEADER +
        '  Java formatter: no Java formatter runs (used by 10 of 10 measured files)\n' +
        '  Java line length: 120 columns (used by 10 of 10 measured files)\n',
    });
  });
});
