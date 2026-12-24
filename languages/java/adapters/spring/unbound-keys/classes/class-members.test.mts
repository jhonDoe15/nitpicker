import { describe, expect, it } from 'vitest';
import { classesIn } from './class-members.mts';
import { lastArgument, typeParts } from './property-types.mts';
import { closingIndex } from './source-structure.mts';

function members(code: string, kotlin = false): string[][] {
  return classesIn({ code, kotlin }).map((declared) =>
    declared.members.map(({ name, type }) => `${name}:${String(type)}`),
  );
}

describe('classesIn', () => {
  it('reads Kotlin constructors after generics and keywords, typed properties only', () => {
    const code = [
      'class Pool<T> private constructor(val size: Int, name, val idle = 1, ?) {',
      '  val wait',
      '  var max: Long = 2',
      '}',
    ].join('\n');

    expect(members(code, true)).toEqual([['size:Int', 'wait:undefined', 'max:Long']]);
  });

  it('reads setters, constructors and fields of Java, skipping what names no property', () => {
    const code = [
      'class Pool {',
      '  Pool(int size, int) {}',
      '  void setIdle(value) {}',
      '  static int shared;',
      '  int first, second;',
      '  @Override;',
      '  ?;',
      '}',
    ].join('\n');

    expect(members(code)).toEqual([['size:int', 'Idle:undefined', 'first:int', 'second:int']]);
  });

  it('gives a declaration without a body no members', () => {
    expect([members('class Later extends Base'), members('class Empty()', true)]).toEqual([
      [[]],
      [[]],
    ]);
  });
});

describe('property types', () => {
  it('reads the last type argument and treats a missing type as unknown', () => {
    expect([lastArgument('String, out Map<String, Integer>'), typeParts(undefined).known]).toEqual([
      'Map<String, Integer>',
      false,
    ]);
  });
});

describe('closingIndex', () => {
  it('runs to the end of the text from a character that opens nothing', () => {
    expect(closingIndex('abc', 0)).toBe(3);
  });
});
