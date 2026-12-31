import { describe, expect, it } from 'vitest';
import { isSideEffectFree, pureCallKind } from './purity.mts';
import { term } from './terms.mts';
import { and, binary, call, member, name, not, number, text } from './test-support/build.mts';
import type { Term } from './typed/term-types.mts';

const math = (method: string, ...args: Term[]): Term => call(member(name('Math'), method), ...args);

describe('side-effect-free operands', () => {
  it.each([
    ['a local', name('count'), true],
    ['a literal', text('a'), true],
    ['arithmetic on locals', binary('*', name('a'), number(2)), true],
    ['a strict equality of locals', binary('===', name('a'), name('b')), true],
    ['a negated local', not(name('done')), true],
    ['a field read', member(name('user'), 'name'), true],
    ['a pure library call', math('abs', name('a')), true],
    ['a string read', call(member(name('label'), 'startsWith'), text('x')), true],
    ['a chain of locals', and(name('a'), name('b')), true],
    ['a chain with a call to own code', and(name('a'), call(name('load'))), false],
    ['a random number', math('random'), false],
    ['a call to own code', call(name('load')), false],
    ['a division, which can throw on zero in Java', binary('/', name('a'), name('b')), false],
    ['an assignment the producer could not model', term('opaque', 'a = 1'), false],
  ])('classifies %s', (_case, node, sideEffectFree) => {
    expect(isSideEffectFree(node)).toBe(sideEffectFree);
  });
});

describe('kinds of pure library calls', () => {
  it.each([
    ['a static math call', member(name('Math'), 'abs'), 'static'],
    [
      'a string read, which can throw on a missing receiver',
      member(name('label'), 'startsWith'),
      'read',
    ],
    ['a random number', member(name('Math'), 'random'), undefined],
    ['a call of a pure static method', member(name('Integer'), 'compare'), 'static'],
    ['a call to own code', name('load'), undefined],
  ])('classifies %s', (_case, callee, kind) => {
    expect(pureCallKind(callee)).toBe(kind);
  });
});
