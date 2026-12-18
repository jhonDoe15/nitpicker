import { describe, expect, it } from 'vitest';
import {
  JAVA_FORMATTER,
  JAVA_FORMATTER_VERSION,
  JAVA_INDENTATION_ID,
  JAVA_LINE_LENGTH_ID,
} from '../catalog/conventions/java-conventions.mts';
import { sourceWith } from './build-style/__tests__/convention-source.mts';
import { javaProjectStyle } from './java-project-style.mts';

const NOT_FORMATTED =
  'Javadoc formatting (formatJavadoc) is not checked: the palantir-java-format command line cannot format it';

function derivedNote(files: Record<string, string>, source = 'majority'): string | undefined {
  const style = javaProjectStyle({ config: {}, source: sourceWith(files) });
  style.derive({
    [JAVA_FORMATTER]: { choice: 'palantir', source, from: 'the vote', counts: {}, files: 4 },
  });
  return style.note(JAVA_FORMATTER);
}

const SAMPLED = 12;
const MEASURED = 5;
const DEFAULT_WIDTH = '120';
const NO_WIDTH =
  'nitpicker\'s default with no formatter: no clear width in 5 measured files; pin "conventions.java.lineLength" to change it';

function entry(choice: string, source: string, files: number, counts: Record<string, number> = {}) {
  return { choice, source, from: 'the vote', counts, files };
}

describe('javaProjectStyle', () => {
  it('derives nothing when no formatter was measured', () => {
    const style = javaProjectStyle({ config: {}, source: sourceWith({}) });

    expect(style.derive({})).toEqual({});
    expect(style.note(JAVA_FORMATTER)).toBeUndefined();
  });

  it.each([
    [
      'palantir with its defaults',
      "spotless { java { palantirJavaFormat('2.50.0') } }",
      'version 2.50.0, Javadoc left as written, long strings not reflowed',
    ],
    [
      'palantir formatting Javadoc',
      'spotless { java { palantirJavaFormat("2.90.0").formatJavadoc(true) } }',
      `version 2.90.0, ${NOT_FORMATTED}, long strings not reflowed`,
    ],
    [
      'google reflowing long strings',
      'spotless { java { googleJavaFormat("1.25.2").reflowLongStrings() } }',
      'version 1.25.2, Javadoc formatted, long strings reflowed',
    ],
    [
      'google without a version',
      'spotless { java { googleJavaFormat() } }',
      'Javadoc formatted, long strings not reflowed',
    ],
    [
      'the palantir plugin, which carries no version or options',
      "plugins { id 'com.palantir.java-format' version '2.50.0' }",
      undefined,
    ],
  ])('describes the declared formatter: %s', (_name, build, note) => {
    expect(derivedNote({ 'build.gradle': build })).toBe(note);
  });

  it('has no note for another convention', () => {
    const style = javaProjectStyle({ config: {}, source: sourceWith({}) });

    expect(style.note('java-indentation')).toBeUndefined();
  });

  it.each([
    [
      'no declared formatter and no clear vote, with a pinned version and a default width',
      {},
      {
        [JAVA_FORMATTER]: entry('none', 'default', SAMPLED, { google: 2 }),
        [JAVA_LINE_LENGTH_ID]: entry('100', 'default', MEASURED),
        [JAVA_FORMATTER_VERSION]: entry('1', 'pinned', MEASURED),
      },
      {
        [JAVA_FORMATTER]: {
          choice: 'none',
          from: 'the Java files: no formatter is declared and the vote is not clear (google 2 of 2 voting files; a formatter needs 75% of at least 10); pin "conventions.java.formatter" to "google" or "palantir" to check one; "conventions.java.formatterVersion" applies only once a formatter runs',
        },
        [JAVA_LINE_LENGTH_ID]: { choice: DEFAULT_WIDTH, from: NO_WIDTH },
      },
    ],
    [
      'a declared google formatter',
      { 'build.gradle': 'spotless { java { googleJavaFormat("1.25.2") } }' },
      {
        [JAVA_FORMATTER]: entry('none', 'majority', SAMPLED),
        [JAVA_INDENTATION_ID]: entry('2', 'default', MEASURED),
      },
      {
        [JAVA_FORMATTER]: { choice: 'google', from: 'your build file' },
        'java.formatterVersion': { choice: '1.25.2', from: 'your build file' },
        'java.formatterOptions': { choice: ['skipReflowingLongStrings'], from: 'your build file' },
        [JAVA_LINE_LENGTH_ID]: { choice: '100', from: 'google-java-format' },
        [JAVA_INDENTATION_ID]: { choice: '2', from: 'google-java-format' },
      },
    ],
    [
      'a declared palantir formatter beside a project indentation',
      { 'build.gradle': "spotless { java { palantirJavaFormat('2.50.0') } }" },
      {
        [JAVA_FORMATTER]: entry('none', 'majority', SAMPLED),
        [JAVA_INDENTATION_ID]: entry('2', 'project', MEASURED),
      },
      {
        [JAVA_FORMATTER]: { choice: 'palantir', from: 'your build file' },
        'java.formatterVersion': { choice: '2.50.0', from: 'your build file' },
        'java.formatterOptions': {
          choice: ['skipJavadocFormatting', 'skipReflowingLongStrings'],
          from: 'your build file',
        },
        [JAVA_LINE_LENGTH_ID]: { choice: '120', from: 'palantir-java-format' },
      },
    ],
    [
      'a formatter chosen by the vote',
      {},
      { [JAVA_FORMATTER]: entry('google', 'majority', SAMPLED) },
      { [JAVA_LINE_LENGTH_ID]: { choice: '100', from: 'google-java-format' } },
    ],
    [
      'a vote for no formatter with a default width',
      {},
      {
        [JAVA_FORMATTER]: entry('none', 'majority', SAMPLED),
        [JAVA_LINE_LENGTH_ID]: entry('100', 'default', MEASURED),
      },
      { [JAVA_LINE_LENGTH_ID]: { choice: DEFAULT_WIDTH, from: NO_WIDTH } },
    ],
    [
      'a formatter pinned to none with a default width',
      {},
      {
        [JAVA_FORMATTER]: entry('none', 'pinned', SAMPLED),
        [JAVA_LINE_LENGTH_ID]: entry('100', 'default', MEASURED),
      },
      { [JAVA_LINE_LENGTH_ID]: { choice: DEFAULT_WIDTH, from: NO_WIDTH } },
    ],
    [
      'a pinned palantir formatter beside a project indentation',
      {},
      {
        [JAVA_FORMATTER]: entry('palantir', 'pinned', SAMPLED),
        [JAVA_INDENTATION_ID]: entry('2', 'project', MEASURED),
      },
      { [JAVA_LINE_LENGTH_ID]: { choice: '120', from: 'palantir-java-format' } },
    ],
  ])('derives the choices of %s', (_name, files, detected, expected) => {
    const style = javaProjectStyle({ config: {}, source: sourceWith(files) });

    expect(style.derive(detected)).toEqual(expected);
  });

  it('names the pin that a formatter pin contradicts', () => {
    const style = javaProjectStyle({ config: {}, source: sourceWith({}) });
    const detected = {
      [JAVA_FORMATTER]: entry('google', 'pinned', SAMPLED),
      [JAVA_LINE_LENGTH_ID]: entry('120', 'pinned', MEASURED),
    };

    expect(() => style.derive(detected)).toThrow(
      '"conventions.java.lineLength" is "120", but google-java-format (pinned in nitpicker.config.json) fixes it at "100". Remove the pin, or pin "conventions.java.formatter" to "none"',
    );
  });
});
