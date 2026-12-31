import { describe, expect, it } from 'vitest';
import { PROJECT, useTempProjects } from '../../test-support/temp-projects.mts';
import { readMaxValueFindings } from '../max-value-sums.mts';

const projectWith = useTempProjects('nitpicker-jvm-max-frames-');

function lines(file: string, text: string) {
  const root = projectWith({ [file]: text });
  return readMaxValueFindings(root, { projects: [PROJECT], kotlin: file.endsWith('.kt') }).map(
    ({ location }) => location.line,
  );
}

const java = (body: string) => lines('src/main/java/A.java', `class A {\n${body}\n}\n`);
const kotlin = (body: string) => lines('src/main/kotlin/A.kt', `${body}\n`);

describe('where a maximum value comes from', () => {
  it('is a long maximum written as a number', () => {
    expect(
      java(
        '  static final long LIMIT = 9223372036854775807L;\n' +
          '  int f(String text, int start) { return Math.min(start + LIMIT, text.length()); }',
      ),
    ).toEqual([3]);
  });

  it('is not an assignment to a member of another object', () => {
    expect(
      java(
        '  int width;\n  void set(A other) { other.width = Integer.MAX_VALUE; }\n' +
          '  int f(String text, int start) { return Math.min(start + width, text.length()); }',
      ),
    ).toEqual([]);
  });

  it('is a positional argument in Kotlin', () => {
    expect(
      kotlin(
        'fun cut(text: String, width: Int, start: Int = 0) = min(start + width, text.length)\n' +
          'fun whole(text: String) = cut(text, Int.MAX_VALUE)',
      ),
    ).toEqual([1]);
  });

  it('is not the field when a local array or generic of the same name shadows it', () => {
    const field = '  static final int width = Integer.MAX_VALUE;\n';
    const sum = 'return Math.min(start + width, text.length());';
    const shadowed = (local: string) =>
      java(`${field}  int f(String text, int start) { ${local} ${sum} }`);
    expect(shadowed('int[] width = sizes();')).toEqual([]);
    expect(shadowed('List<String> width = names();')).toEqual([]);
    expect(java(`${field}  int f(String text, int start) { ${sum} }`)).toEqual([3]);
  });

  it('is not a sum outside any method', () => {
    expect(java('  static final int ALL = Integer.MAX_VALUE;\n  int next = ALL + 1;')).toEqual([]);
  });
});
