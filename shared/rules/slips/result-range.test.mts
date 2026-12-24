import { describe, expect, it } from 'vitest';
import { make } from '../../near-duplicates/tree/nodes.mts';
import type { TreeNode } from '../../near-duplicates/tree/tree-types.mts';
import { resultRangeSlips } from './result-range.mts';

const SIGN = 'sign';
const MISSED = 'missed';

function name(value: string, text?: string): TreeNode {
  return make('name', [], text === undefined ? { value } : { value, text });
}

function number(value: string): TreeNode {
  return make('literal', [], { literal: 'number', value });
}

function negative(operand: TreeNode): TreeNode {
  return make('unary', [operand], { value: '-' });
}

function method(receiver: TreeNode, value: string, ...given: TreeNode[]): TreeNode {
  return make('call', [make('member', [receiver], { value }), ...given]);
}

function compared(left: TreeNode, operator: string, right: TreeNode): TreeNode {
  return make('binary', [left, right], { value: operator });
}

function declared(type: string, variable: string): TreeNode {
  return make('declare', [make('type', [], { value: type }), name(variable), make('none')]);
}

function kinds(file: string, ...statements: TreeNode[]): string[] {
  return resultRangeSlips(make('block', statements), file).map(({ subject }) =>
    subject.includes('sign-only') ? SIGN : MISSED,
  );
}

const A = name('a');
const B = name('b');
const compareTo = method(A, 'compareTo', B);

describe('a sign-only comparison result', () => {
  const one = number('1');

  it.each([
    ['== 1', '==', one, [SIGN]],
    ['== 0', '==', number('0'), []],
    ['> 0L', '>', number('0L'), []],
    ['> 1', '>', one, [SIGN]],
    ['>= 2', '>=', number('2'), [SIGN]],
    ['>= 1', '>=', one, []],
    ['< -1', '<', negative(one), [SIGN]],
    ['<= -2', '<=', negative(number('2')), [SIGN]],
    ['<= -1', '<=', negative(one), []],
    ['== - -1', '==', negative(negative(one)), [SIGN]],
    ['== an empty number', '==', number(''), []],
    ['== an unreadable number', '==', number('1e999'), []],
    ['== a name', '==', B, []],
    ['== a minus without an operand', '==', make('unary', [], { value: '-' }), []],
    ['+ 1', '+', one, []],
  ])('judges compareTo %s', (_name, operator, other, expected) => {
    expect(kinds('A.kt', compared(compareTo, operator, other))).toEqual(expected);
  });

  it('turns the operator round when the number comes first', () => {
    expect(kinds('A.kt', compared(one, '<', compareTo))).toEqual([SIGN]);
    expect(kinds('A.kt', compared(one, '==', compareTo))).toEqual([SIGN]);
  });

  it.each([
    ['one operand', make('binary', [compareTo], { value: '==' })],
    ['no operator', make('binary', [compareTo, one])],
  ])('ignores a comparison with %s', (_name, node) => {
    expect(kinds('A.kt', node)).toEqual([]);
  });

  it('names the method when the comparison has no text', () => {
    const slips = resultRangeSlips(compared(compareTo, '==', one), 'A.kt');

    expect(slips.map(({ subject }) => subject)).toEqual([
      '`compareTo` compares a sign-only result with a value other than 0: `compareTo` may return any positive or negative number',
    ]);
  });

  const call = (callee: TreeNode) => compared(make('call', [callee, A, B]), '==', one);
  const comparator = declared('(a: T, b: T) => number', 'compare');

  it.each([
    ['a comparator of that type', 'a.ts', [comparator, call(name('compare'))], [SIGN]],
    ['an untyped function', 'a.ts', [call(name('compare'))], []],
    [
      'a typed function not named to compare',
      'a.ts',
      [declared('(a, b) => number', 'add'), call(name('add'))],
      [],
    ],
    ['a callee that is no name', 'a.ts', [call(make('lambda'))], []],
    ['a Kotlin helper', 'A.kt', [call(name('compareValues', 'util.compareValues'))], [SIGN]],
    ['a Kotlin function of its own', 'A.kt', [call(name('compare'))], []],
    [
      'a method of a collator',
      'A.kt',
      [declared('Collator', 'c'), compared(method(name('c'), 'compare', A, B), '==', one)],
      [SIGN],
    ],
    ['a method of an unknown owner', 'A.kt', [compared(method(A, 'compare', B), '==', one)], []],
    [
      'a method of a computed owner',
      'A.kt',
      [compared(method(method(A, 'get'), 'compare', B), '==', one)],
      [],
    ],
  ])('reads %s', (_name, file, statements, expected) => {
    expect(kinds(file, ...statements)).toEqual(expected);
  });
});

describe('a search result tested as if 0 meant none', () => {
  const found = { ...method(name('s'), 'indexOf', B), text: 's.indexOf(b)' };
  const missed = compared(found, '>', number('0'));

  it.each(['a.ts', 'a.py', 'a.go', 'A.java', 'A.kt'])('knows the language of %s', (file) => {
    const search = file === 'a.py' ? 'find' : file === 'a.go' ? 'Index' : 'indexOf';
    const owner = file === 'a.go' ? name('strings') : name('s');
    const list = file === 'A.java' ? [declared('java.util.List', 's')] : [];
    const test = compared(method(owner, search, B), '>', number('0'));

    expect(kinds(file, ...list, test)).toEqual([MISSED]);
  });

  it.each([
    ['a Go method of a value', 'a.go', compared(method(A, 'Index', B), '>', number('0'))],
    [
      'a Go method of a computed owner',
      'a.go',
      compared(method(method(A, 'get'), 'Index', B), '>', number('0')),
    ],
    ['a Java method of an unknown owner', 'A.java', missed],
    ['a plain function', 'a.ts', compared(make('call', [name('indexOf'), B]), '>', number('0'))],
  ])('ignores %s', (_name, file, test) => {
    expect(kinds(file, test)).toEqual([]);
  });

  const item = (value: string, ...given: TreeNode[]) => method(A, value, ...given);

  it.each([
    ['reads index 0', make('index', [A, number('0')]), []],
    ['reads index 1', make('index', [A, number('1')]), [MISSED]],
    ['gets item 0', item('get', number('0')), []],
    ['gets item 1', item('get', number('1')), [MISSED]],
    ['takes the first item', item('first'), []],
    ['asks for the first item of something', item('first', B), [MISSED]],
    ['tests the same search for 0', compared(found, '==', number('0')), []],
  ])('looks for code that %s', (_name, other, expected) => {
    expect(kinds('a.ts', missed, other)).toEqual(expected);
  });
});
