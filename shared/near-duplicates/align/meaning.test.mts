import { describe, expect, it } from 'vitest';
import type { TreeNode } from '../tree/tree-types.mts';
import { isUnlike, namesUnlikeItems, sameMeaning, withLikeSignatures } from './meaning.mts';

function node(value: string, item?: string, kind = 'name'): TreeNode {
  return { kind, value, children: [], ...(item === undefined ? {} : { item }) };
}

function holding(...children: TreeNode[]): TreeNode {
  return { kind: 'call', children };
}

describe('comparing two names by what they stand for', () => {
  it.each([
    ['one spelling and no item', node('entry'), node('entry'), true],
    ['two spellings and no item', node('entry'), node('row'), false],
    [
      'one spelling where only one side has an item',
      node('entry', 'a::entry'),
      node('entry'),
      true,
    ],
    ['one item under two spellings', node('entry', 'a::entry'), node('a::entry', 'a::entry'), true],
    ['two items under one spelling', node('entry', 'a::entry'), node('entry', 'b::entry'), false],
    ['a part that is not placed', node('V<T>', 'Vec < ?T >'), node('V<T>', 'Vec < a::T >'), true],
    ['another placed part', node('V<T>', 'Vec < b::T >'), node('V<T>', 'Vec < a::T >'), false],
    ['another number of parts', node('V', '?V'), node('V', 'Vec < a::T >'), false],
    ['unplaced parts of two spellings', node('V', '?V'), node('W', '?W'), false],
  ])('compares %s', (_, left, right, same) => {
    expect([sameMeaning(left, right), sameMeaning(right, left)]).toEqual([same, same]);
  });

  it.each([
    ['one spelling for two items', node('entry', 'a::entry'), node('entry', 'b::entry'), true],
    ['a path and a bare name', node('a::entry', 'a::entry'), node('entry', 'b::entry'), true],
    ['two functions of one module', node('a::x', 'a::x'), node('a::y', 'a::y'), false],
    [
      'one function name of two types',
      node('Row::new', 'Row::new'),
      node('Cell::new', 'Cell::new'),
      false,
    ],
    ['one item', node('entry', 'a::entry'), node('a::entry', 'a::entry'), false],
    ['a name that is not placed', node('a::entry', 'a::entry'), node('entry'), false],
    [
      'types under two paths',
      node('a::Row', 'a::Row', 'type'),
      node('Row', 'b::Row', 'type'),
      false,
    ],
    ['types under one name', node('Row', 'a::Row', 'type'), node('Row', 'b::Row', 'type'), true],
  ])('tells whether %s only look the same', (_, left, right, unlike) => {
    expect([isUnlike(left, right), isUnlike(right, left)]).toEqual([unlike, unlike]);
  });
});

describe('two trees that use one name for two items', () => {
  const ofA = node('entry', 'a::entry');
  const ofB = node('entry', 'b::entry');

  it.each([
    ['holds two items', holding(ofA), holding(ofB), true],
    ['holds one item', holding(ofA), holding(ofA), false],
    ['shares one of its items', holding(ofA, node('b::entry', 'b::entry')), holding(ofB), false],
    ['holds no items', holding(node('entry')), holding(ofB), false],
  ])('sees a tree that %s', (_, left, right, unlike) => {
    expect(namesUnlikeItems([left, right])).toBe(unlike);
  });

  it('leaves out only the pairs whose signature does', () => {
    const plain = node('x');
    const side = (...children: TreeNode[]) => ({ tree: { kind: 'function', children } });
    const inBody = [side(plain, plain, ofA), side(plain, plain, ofB)] as const;
    const inSignature = [side(ofA, plain, plain), side(ofB, plain, plain)] as const;

    expect(withLikeSignatures([inBody, inSignature])).toEqual([inBody]);
  });
});
