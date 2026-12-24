import { describe, expect, it } from 'vitest';
import { and, call, member, name } from '../test-support/build.mts';
import { print } from '../print.mts';
import { guardedLeaves } from './guards.mts';
import { PYTHON_STYLE, renderSkeleton } from './render.mts';
import { chain, negation, skeletonOf } from './skeleton.mts';
import type { Leaf, Skeleton } from '../typed/skeleton-types.mts';
import type { Term } from '../typed/term-types.mts';

const leaf = (term: Term): Leaf => ({ op: 'leaf', term, text: print(term) });
const a = leaf(name('a'));
const b = leaf(name('b'));
const c = leaf(name('c'));

describe('rendering a condition', () => {
  it.each<[string, Skeleton, string]>([
    ['a double negation', negation(negation(a)), '!!a'],
    ['a negated chain', negation(chain('and', [a, b])), '!(a && b)'],
    ['a negated double chain', negation(negation(chain('or', [a, b]))), '!!(a || b)'],
    ['a disjunction inside a conjunction', chain('and', [chain('or', [a, b]), c]), '(a || b) && c'],
    ['a conjunction inside a disjunction', chain('or', [chain('and', [a, b]), c]), 'a && b || c'],
  ])('writes %s', (_case, skeleton, expected) => {
    expect(renderSkeleton(skeleton)).toBe(expected);
  });

  it('writes Python operators', () => {
    expect(renderSkeleton(negation(chain('or', [a, b])), PYTHON_STYLE)).toBe('not (a or b)');
  });
});

describe('which calls need their arguments guarded', () => {
  const user = name('user');
  const source = { rootContext: undefined, children: () => undefined, text: print };

  function throwers(receiver: string, method: string): string[] | undefined {
    const applied = call(member(name(receiver), method), user);
    const skeleton = skeletonOf(and(name(receiver), applied), source);
    const guard = guardedLeaves(skeleton, { booleanContext: true });
    return guard === undefined ? undefined : [...guard.throwers].map(({ text }) => text);
  }

  it('asks only a method call for its argument, not a static call', () => {
    expect([throwers('Math', 'abs'), throwers('rules', 'allow')]).toEqual([
      ['Math.abs(user)'],
      undefined,
    ]);
  });
});
