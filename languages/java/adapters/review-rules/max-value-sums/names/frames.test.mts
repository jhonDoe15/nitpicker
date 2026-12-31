import { describe, expect, it } from 'vitest';
import { frameAt, parseSource } from '../source/source-file.mts';
import { lineAt, openerAt, partnerAt } from '../source/positions.mts';
import { PROJECT, useTempProjects } from '../../test-support/temp-projects.mts';
import { readMaxValueFindings } from '../max-value-sums.mts';

const projectWith = useTempProjects('nitpicker-jvm-max-frames-');

function source(text: string, kotlin = false) {
  return parseSource(text, { file: kotlin ? 'A.kt' : 'A.java', kotlin });
}

function lines(file: string, text: string) {
  const root = projectWith({ [file]: text });
  return readMaxValueFindings(root, { projects: [PROJECT], kotlin: file.endsWith('.kt') }).map(
    ({ location }) => location.line,
  );
}

const java = (body: string) => lines('src/main/java/A.java', `class A {\n${body}\n}\n`);
const kotlin = (body: string) => lines('src/main/kotlin/A.kt', `${body}\n`);

describe('the frames of a source file', () => {
  it('take parameters only from typed declarations', () => {
    expect(source('void f(value) { }').frames.map(({ params }) => params)).toEqual([[]]);
    expect(source('fun f(value) = 1', true).frames.map(({ params }) => params)).toEqual([[]]);
  });

  it('are none for a function keyword without a parameter list', () => {
    expect(source('fun', true).frames).toEqual([]);
  });

  it('are none for a Kotlin function without a body', () => {
    expect(source('interface A { fun f(): Int; val b: Int }', true).frames).toEqual([]);
  });

  it('hold their parameters and their body, but not what lies between', () => {
    const file = source('void f(int a) throws E { g(); }');
    const names = [0, 3, 6, 9].map((index) => frameAt(file, index)?.name);
    expect(names).toEqual([undefined, 'f', undefined, 'f']);
  });

  it('pair no bracket with a closer that nothing opened', () => {
    expect([...source(') (').partner]).toEqual([-1, -1]);
  });

  it('read a position outside the file as unpaired, unopened and on no line', () => {
    const file = source('a');
    expect([partnerAt(file, 9), openerAt(file, 9), lineAt(file.tokens, 9)]).toEqual([-1, -1, 0]);
  });
});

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
