import { describe, expect, it } from 'vitest';
import { readWorkspaceFile, withWorkspace, writeWorkspaceFile } from './formatter-run.mts';
import { javaFormat, unlessRefuted } from './java-format.mts';

const FORMATTED = 'class A {}\n';

function formatting(changed: readonly string[]) {
  return (sources: ReadonlyMap<string, string | Uint8Array>) => ({
    formatted: new Map(
      [...sources].map(([name, text]): [string, string] => [
        name,
        changed.includes(name) ? FORMATTED : String(text),
      ]),
    ),
    unformattable: [],
  });
}

const SOURCES = new Map([
  ['A.java', 'class A{}\n'],
  ['B.java', 'class B{}\n'],
  ['C.java', 'class C {}\r\n'],
  ['D.java', 'class D {}\n'],
]);

describe('javaFormat', () => {
  it('refuses a style that is no Java formatter', () => {
    const request = { classpath: [], java: 'java', executeFixCommand: () => '' };

    expect(() => javaFormat({ ...request, style: 'tabs' })).toThrow('tabs is not a Java formatter');
  });
});

describe('unlessRefuted', () => {
  it('formats when the formatter changes half of the files or fewer', () => {
    const { format, notes } = unlessRefuted(
      formatting(['A.java', 'B.java']),
      'palantir-java-format',
    );

    expect(format(SOURCES).formatted.get('A.java')).toBe(FORMATTED);
    expect(notes()).toEqual([]);
  });

  it('rewrites nothing and says why when the formatter would change most files', () => {
    const { format, notes } = unlessRefuted(
      formatting(['A.java', 'B.java', 'D.java']),
      'palantir-java-format',
    );

    expect(format(SOURCES).formatted).toEqual(SOURCES);
    expect(notes()).toEqual([
      'palantir-java-format was chosen from the files\' layout, not from the build, but would change 3 of 4 Java files, so the project does not follow it and Java files were not rewritten: pin "conventions.java.formatter" to format them anyway',
    ]);
  });

  it('does not count a file whose only change is its line endings', () => {
    function crlf(sources: ReadonlyMap<string, string | Uint8Array>) {
      return {
        formatted: new Map(
          [...sources].map(([name, text]): [string, string] => [
            name,
            String(text).replaceAll('\r\n', '\n'),
          ]),
        ),
        unformattable: [],
      };
    }
    const { format, notes } = unlessRefuted(crlf, 'google-java-format');
    format(SOURCES);

    expect(notes()).toEqual([]);
  });

  it('reads sources given as bytes, and hands them back as text when it refuses', () => {
    const bytes = new Map([
      ['A.java', new TextEncoder().encode('class A{}\n')],
      ['B.java', new TextEncoder().encode('class B{}\n')],
    ]);
    const { format, notes } = unlessRefuted(formatting(['A.java', 'B.java']), 'google-java-format');

    expect(format(bytes).formatted).toEqual(
      new Map([
        ['A.java', 'class A{}\n'],
        ['B.java', 'class B{}\n'],
      ]),
    );
    expect(notes()).toHaveLength(1);
  });
});

describe('readWorkspaceFile', () => {
  it('refuses what a formatter wrote in another encoding', () => {
    expect(() =>
      withWorkspace((directory) => {
        writeWorkspaceFile(directory, 'A.java', new Uint8Array([0xff, 0xfe]));
        return readWorkspaceFile(directory, 'A.java');
      }),
    ).toThrow('The formatter wrote A.java in an encoding other than UTF-8');
  });
});
