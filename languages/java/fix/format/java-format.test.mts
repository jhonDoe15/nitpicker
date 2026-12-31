import { readFileSync, writeFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import type { FixInvocation } from '../../../../core/fix/typed/fix-types.mts';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import {
  engineFlags,
  fakeFormatEngine,
} from '../../builds/format/test-support/fake-format-engine.mts';
import { readWorkspaceFile, withWorkspace, writeWorkspaceFile } from './formatter-run.mts';
import { javaFormat, unlessRefuted } from './java-format.mts';

const projectWith = useTempProjects('nitpicker-java-format-fix-');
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

  const google = { style: 'google', version: '1.35.0' };

  function formatWithEngine(names: readonly string[], status = 0, style = google) {
    const passed: string[] = [];
    const root = projectWith({});
    const format = javaFormat({
      ...style,
      classpath: ['formatter.jar'],
      java: 'java',
      environment: fakeFormatEngine(root),
      executeFixCommand: ({ args }: FixInvocation) => {
        const list = args.find((argument) => argument.startsWith('@'))?.slice(1);
        const words = list === undefined ? args : readFileSync(list, 'utf8').split(/["\n]+/u);
        const files = words.filter((word) => word.endsWith('.java'));
        for (const file of files) {
          passed.push(readFileSync(file, 'utf8'));
          writeFileSync(file, 'formatter\n');
        }
        const named = status === 1 ? `${String(files[0])}:1:1: error: bad` : 'no such option';
        return { status, stdout: '', stderr: status === 0 ? '' : named };
      },
    });
    const result = format(new Map(names.map((name) => [name, `source of ${name}\n`])));
    return { ...result, passed, root };
  }

  it('gives the formatter only the files that the engine left, as they were', () => {
    const { formatted, unformattable, passed } = formatWithEngine(['A.java', 'BLeft.java']);

    expect(formatted).toEqual(
      new Map([
        ['A.java', 'engine\n'],
        ['BLeft.java', 'formatter\n'],
      ]),
    );
    expect(unformattable).toEqual([]);
    expect(passed).toEqual(['source of BLeft.java\n']);
  });

  it('starts no formatter when the engine formats every file', () => {
    const { formatted, passed } = formatWithEngine(['A.java']);

    expect(formatted).toEqual(new Map([['A.java', 'engine\n']]));
    expect(passed).toEqual([]);
  });

  it('asks the engine for the style of palantir', () => {
    const palantir = { style: 'palantir', version: '2.99.0' };
    const { formatted, root } = formatWithEngine(['A.java'], 0, palantir);

    expect(formatted).toEqual(new Map([['A.java', 'engine\n']]));
    expect(engineFlags(root)).toEqual([
      ...['--files', '--out', '--left', '--formatter-version', '2.99.0', '--palantir', '--replace'],
    ]);
  });

  it('names a file that neither can format', () => {
    expect(formatWithEngine(['A.java', 'BLeft.java'], 1).unformattable).toEqual(['BLeft.java']);
  });

  it('fails with what the formatter said when that names no file', () => {
    expect(() => formatWithEngine(['BLeft.java'], 2)).toThrow(
      'google-java-format failed with exit code 2: no such option',
    );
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
