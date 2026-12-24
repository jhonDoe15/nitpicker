import { AST_NODE_TYPES } from '@typescript-eslint/utils';
import { describe, expect, it } from 'vitest';
import { isEmptyLiteral, nonEmptyComparison, nullishName } from '../weak-assertion/values.mts';
import { parsedExpression } from '../../test-support/parsing/parsed.mts';

describe('nullishName', () => {
  it.each([
    ['null', 'null'],
    ['undefined', 'undefined'],
    ['void 0', 'undefined'],
    ['void run()', undefined],
    ['-1', undefined],
    ['value', undefined],
    ['0', undefined],
  ])('names %s', (code, name) => {
    expect(nullishName(parsedExpression(code))).toBe(name);
  });
});

describe('isEmptyLiteral', () => {
  it.each([
    ['[]', true],
    ['[1]', false],
    ["''", true],
    ["'a'", false],
    ['``', true],
    ['`a`', false],
    ['`${a}`', false],
    ['{}', false],
  ])('judges %s', (code, empty) => {
    expect(isEmptyLiteral(parsedExpression(code))).toBe(empty);
  });
});

function sides(code: string): string[] | undefined {
  const found = nonEmptyComparison(parsedExpression(code));
  return found && [found.subject.type, found.bound.type];
}

const MEMBER_FIRST = [AST_NODE_TYPES.MemberExpression, AST_NODE_TYPES.Literal];

describe('nonEmptyComparison', () => {
  it.each([
    'a.length > 0',
    '0 < a.length',
    'a.size >= 1',
    '1 <= a.size',
    'a.length !== 0',
    '0 != a.length',
  ])('splits %s into the sized value and its bound', (code) => {
    expect(sides(code)).toEqual(MEMBER_FIRST);
  });

  it.each(['a.length > 1', 'a > 0', 'a.length !== 1', 'a !== 0', 'a.length === 0', 'run()'])(
    'ignores %s',
    (code) => {
      expect(sides(code)).toBeUndefined();
    },
  );
});
