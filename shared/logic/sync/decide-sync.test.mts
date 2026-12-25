import { describe, expect, it } from 'vitest';
import { counterexampleSync, decideSync } from './decide-sync.mts';
import { term } from '../terms.mts';
import { required } from '../typed/term-parts.mts';
import {
  and,
  binary,
  call,
  integer,
  number,
  member,
  name,
  not,
  or,
  text,
} from '../test-support/build.mts';

const x = name('x');
const y = name('y');
const count = integer(name('count'));
const total = integer(name('total'));
const allowed = call(member(name('rules'), 'allow'), name('user'));
const array = term('opaque', '[]');

describe('deciding a condition under earlier guards', () => {
  it.each([
    [
      'a bound an earlier bound rules out',
      [binary('>=', x, number(10))],
      binary('<', x, number(5)),
      'false',
    ],
    [
      'a bound an earlier bound implies',
      [binary('>', x, number(3))],
      binary('>', x, number(2)),
      'true',
    ],
    [
      'a bound an earlier bound leaves open',
      [binary('>', x, number(3))],
      binary('>', x, number(5)),
      'open',
    ],
    [
      'a fraction between two bounds',
      [binary('>', x, number(2))],
      binary('<', x, number(3)),
      'open',
    ],
    [
      'the same gap for an integer',
      [binary('>', count, number(2))],
      binary('<', count, number(3)),
      'false',
    ],
    ['a value compared with itself, which NaN fails', [], binary('===', x, x), 'open'],
    ['an integer compared with itself', [], binary('===', count, count), 'true'],
    ['a fraction bound', [binary('>', x, number(0.5))], binary('>', x, number(0)), 'true'],
    [
      'an offset on an integer',
      [binary('<', binary('+', count, number(1)), total)],
      binary('<', count, total),
      'true',
    ],
    [
      'an offset on a number that is not known to be an integer',
      [binary('<', binary('+', y, number(1)), x)],
      binary('<', y, x),
      'open',
    ],
    [
      'a value every earlier branch excluded but one',
      [not(binary('===', x, text('a'))), not(binary('===', x, text('b')))],
      or(binary('===', x, text('a')), binary('===', x, text('b'))),
      'false',
    ],
    [
      'a value one earlier branch already took',
      [binary('!==', x, text('a'))],
      binary('===', x, text('a')),
      'false',
    ],
    [
      'two string values that cannot both match',
      [binary('===', x, text('a'))],
      binary('===', x, text('b')),
      'false',
    ],
    [
      'a comparison with a string, which is not ordered as a number',
      [binary('===', x, text('a'))],
      binary('<', x, number(5)),
      'open',
    ],
    ['a call repeated, which may answer differently the second time', [allowed], allowed, 'open'],
    [
      'two object literals, which are never the same object',
      [],
      binary('===', array, array),
      'open',
    ],
    [
      'a path whose guards contradict each other',
      [binary('<', x, number(3)), binary('>', x, number(5))],
      name('ready'),
      'unreachable',
    ],
    [
      'a truth value guarded by its own negation',
      [not(and(name('p'), name('q')))],
      and(name('p'), name('q')),
      'false',
    ],
  ])('answers %s', (_case, conditions, query, answer) => {
    expect(decideSync(conditions, query)).toBe(answer);
  });

  it('treats a repeated call as the same value when the caller says calls are stable', () => {
    expect(decideSync([allowed], allowed, { sameCalls: true })).toBe('true');
  });
});

describe('deciding over integers and explaining a refusal', () => {
  const amount = name('amount');
  const limit = name('limit');
  const doubled = binary('*', limit, number(2));
  const between = and(binary('>', amount, limit), binary('<=', amount, doubled));

  it('proves a fact that holds only for whole numbers in integer mode', () => {
    const query = or(binary('<=', amount, number(1)), binary('>=', amount, number(2)));

    expect(decideSync([], query, { integers: true })).toBe('true');
  });

  it('keeps the same fact open over real numbers', () => {
    const query = or(binary('<=', amount, number(1)), binary('>=', amount, number(2)));

    expect(decideSync([], query)).toBe('open');
  });

  it('names the values of a counterexample to a refuted claim', () => {
    const query = or(not(between), binary('>', amount, doubled));

    expect(counterexampleSync([], query, { integers: true })).toBe(
      'name:"amount" = 0, name:"limit" = -1',
    );
  });

  it('has no counterexample for a claim that holds', () => {
    const query = or(not(between), binary('>', amount, limit));

    expect(counterexampleSync([], query, { integers: true })).toBeUndefined();
  });
});

describe('a counterexample that only a missing number breaks', () => {
  it('names the value NaN', () => {
    const claim = binary('>', x, number(20));

    expect(counterexampleSync([], claim)).toBe('name:"x" = NaN');
  });
});

describe('required', () => {
  it('names what is missing', () => {
    expect(() => {
      required(undefined, 'operand');
    }).toThrow(new TypeError('Missing operand'));
  });
});
