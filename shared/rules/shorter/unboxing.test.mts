import { describe, expect, it } from 'vitest';
import { term } from '../../logic/terms.mts';
import type { Leaf } from '../../logic/typed/skeleton-types.mts';
import type { Term } from '../../logic/typed/term-types.mts';
import { isUnboxingGuard } from './unboxing.mts';

describe('a null check that guards an unboxing', () => {
  const name = term('name', 'count');
  const compare = (operator: string, literal: string | undefined): Term =>
    term('binary', operator, [name, term('literal', literal)]);
  const leafOf = (leaf: Term): Leaf => ({ op: 'leaf', term: leaf, text: 'x' });

  it.each([
    ['a comparison with a number', compare('>', '1'), true],
    ['an equality with a number', compare('==', '1'), true],
    ['a comparison with a text', compare('==', '"a"'), false],
    ['another null check', compare('!=', 'null'), false],
    ['no comparison at all', term('call', undefined, [name]), false],
    ['a comparison with no literal', term('binary', '>', [name, name]), false],
  ])('looks for a use of the checked value in %s', (_name, other, guards) => {
    const check = leafOf(compare('!=', 'null'));

    expect(isUnboxingGuard(check, [check, leafOf(other)])).toBe(guards);
  });

  it('is no guard when the leaf checks nothing for null', () => {
    const leaf = leafOf(compare('>', '1'));

    expect(isUnboxingGuard(leaf, [leaf])).toBe(false);
  });
});
