import { describe, expect, it } from 'vitest';
import { binary, free, local, member, node, num } from '../test-support/flow-nodes.mts';
import type { FlowNode } from '../typed/decided-types.mts';
import { goTypedTree } from './go-typed-tree.mts';
import { typedTree } from './typed-tree.mts';

const types = new Map([['x', 'int']]);
const x = local('x');
const cast = (type: FlowNode, value: FlowNode) =>
  node('expression', { value: 'cast' }, type, value);

describe('the widths of a Java or Kotlin tree', () => {
  const java = { types, kotlin: false };

  it('leaves a cast to something that is no type', () => {
    const tree = cast(local('T'), x);

    expect(typedTree(tree, java).bits).toBeUndefined();
  });

  it('gives a Kotlin cast to Char no width', () => {
    const tree = cast(node('type', { value: 'char' }), x);

    expect(typedTree(tree, { types, kotlin: true }).bits).toBeUndefined();
  });

  it('leaves a conversion of a value without a width', () => {
    const converted = node('call', {}, member(local('y'), 'toLong'));

    expect(typedTree(converted, { types, kotlin: true }).bits).toBeUndefined();
  });

  it('writes a limit that has no source text as its number', () => {
    const limit: FlowNode = { kind: 'member', value: 'MAX_VALUE', children: [free('Integer')] };
    const typed = typedTree(limit, java);

    expect([typed.value, typed.bits, typed.text]).toEqual(['2147483647', 32, undefined]);
  });
});

describe('the widths of a Go tree', () => {
  it('leaves a sum with a number that is no integer', () => {
    const sum = binary('+', x, num('1.5'));

    expect(goTypedTree(sum, { types }).bits).toBeUndefined();
  });

  it('gives a negation of a truth value no width', () => {
    const negated = node('unary', { value: '!' }, x);

    expect(goTypedTree(negated, { types }).bits).toBeUndefined();
  });

  it('gives a sum with a hexadecimal number the width of the other side', () => {
    const sum = binary('+', x, num('0x1f'));

    expect(goTypedTree(sum, { types }).bits).toBe(64);
  });

  it('keeps a member it cannot size', () => {
    expect(goTypedTree(member(x, 'y'), { types }).bits).toBeUndefined();
  });
});
