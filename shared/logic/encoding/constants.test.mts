import { describe, expect, it } from 'vitest';
import { decide } from '../decide.mts';
import { term } from '../terms.mts';
import { binary, name, number, text } from '../test-support/build.mts';
import { constant } from '../test-support/typed.mts';
import { foldedConstant, isFiniteConstant } from './constants.mts';
import type { Term } from '../typed/term-types.mts';

const folded = (node: Term) => foldedConstant(node, node.children).value;
const isFinite = (node: Term) => isFiniteConstant(node, node.children);
const sum = (left: number | string, right: number | string) =>
  binary('+', number(left), number(right));

describe('folding arithmetic on literals', () => {
  it.each([
    ['a sum', sum('1.5', '2'), '3.5'],
    ['a difference', binary('-', number('1.25'), number('2.5')), '-1.25'],
    ['a product', binary('*', number('1.5'), number('2')), '3'],
    ['a negation', term('unary', '-', [number('1.5')]), '-1.5'],
  ])('gives the exact value of %s', (_name, node, value) => {
    expect(folded(node)).toBe(value);
  });

  it.each([
    ['a sum that floats round', sum('0.1', '0.2')],
    ['a sum that a single float rounds', sum('4194304.5', '0.125')],
    ['a sum beyond the exact whole numbers', sum('9007199254740991', '9007199254740991')],
    ['a sum too small to write as a decimal', binary('*', number('0.0001'), number('0.0001'))],
    ['a quotient', binary('/', number('3'), number('2'))],
    ['a text that looks like a number', binary('+', text('1.5'), number('2'))],
    ['a name', binary('+', name('a'), number('2'))],
    ['a sum of a fixed width', binary('+', constant(1), constant(2))],
    ['another unary operator', term('unary', '~', [number('1')])],
  ])('leaves %s alone', (_name, node) => {
    expect(foldedConstant(node, node.children)).toBe(node);
  });

  it('knows which arithmetic on literals is a number', () => {
    const zero = number('0');

    expect([sum('0.1', '0.2'), binary('/', number('3'), number('2'))].map(isFinite)).toEqual([
      true,
      true,
    ]);
    expect([
      isFinite(binary('/', zero, zero)),
      isFinite(binary('%', number('5'), zero)),
      isFinite(binary('+', name('a'), zero)),
    ]).toEqual([false, false, false]);
  });
});

describe('deciding with literals', () => {
  it('reads two spellings of one number as the same value', async () => {
    const [short, long] = ['1.5', '1.50'].map((value) => binary('===', name('a'), number(value)));

    await expect(decide([short!], long!)).resolves.toBe('true');
  });
});
