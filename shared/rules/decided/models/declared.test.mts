import { describe, expect, it } from 'vitest';
import { block, functionOf, local, node, NONE } from '../test-support/flow-nodes.mts';
import { getterTable } from './getters.mts';
import { declaredTypes } from './types.mts';

describe('the types a unit declares', () => {
  it('leaves out a name whose type has no name', () => {
    const declared = node('declare', {}, node('type'), local('x'));

    expect(declaredTypes(functionOf(declared))).toEqual(new Map());
  });
});

describe('the getters of a unit', () => {
  it('counts no function without a block body', () => {
    const tree = node('function', {}, NONE, node('parameters'), NONE);
    const unit = { id: 'a', file: 'A.java', name: 'A.size()', final: true, tree };

    expect(getterTable([unit])).toEqual(new Map());
  });

  it('counts a body that returns a field', () => {
    const body = block(node('return', {}, node('name', { value: 'size', binding: 'free' })));
    const tree = node('function', {}, NONE, node('parameters'), body);
    const unit = { id: 'a', file: 'A.java', name: 'A.size()', final: true, tree };

    expect(getterTable([unit])).toEqual(new Map([['A.java', new Set(['A#size'])]]));
  });
});
