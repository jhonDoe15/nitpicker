import { describe, expect, it } from 'vitest';
import { JAVA_FORMATTER } from '../catalog/conventions/java-conventions.mts';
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
});
