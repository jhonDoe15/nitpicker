import { describe, expect, it } from 'vitest';
import { binary, call, free, local, member, node, NONE, num } from '../test-support/flow-nodes.mts';
import type { FlowNode } from '../typed/decided-types.mts';
import { slipsIn, typedFunction } from '../test-support/decided-in.mts';

const JAVA = 'src/A.java';
const KOTLIN = 'src/A.kt';
const GO = 'app/a.go';
const a = local('a');
const b = local('b');
const lambda = node('lambda', { text: '() -> 0' });

function subjects(value: FlowNode, file = JAVA, name = 'f()', type = 'int'): string[] {
  const returned = node('return', { start: 2 }, value);
  const tree = typedFunction({ a: type, b: type }, returned);
  return slipsIn(tree, file, name).map(({ subject }) => subject.replaceAll(/ = -?\d+/gu, ' = N'));
}

const below = (value: FlowNode) => binary('<', value, num('0'));
const absolute = (value: FlowNode) => call(member(free('Math'), 'abs'), value);

describe('a remainder compared with a positive number', () => {
  const compared = (divisor: FlowNode, remainder: string) =>
    subjects(binary('==', binary('%', a, divisor), num(remainder)), KOTLIN, 'f()', 'Int');

  it('misses the negative numbers', () => {
    expect(compared(num('2'), '1')).toEqual([
      '`a % 2 == 1` never matches a negative value, whose remainder is negative: a = N',
    ]);
  });

  it.each([
    ['a divisor that is no whole number', num('2.5'), '1'],
    ['a remainder that is not positive', num('2'), '0'],
    ['a divisor that is no literal', b, '1'],
  ])('is no slip with %s', (_name, divisor, remainder) => {
    expect(compared(divisor, remainder)).toEqual([]);
  });

  it('is no slip for a value without a width', () => {
    const test = binary('==', binary('%', a, num('2')), num('1'));

    expect(subjects(test, KOTLIN, 'f()', 'Money')).toEqual([]);
  });
});

describe('a difference that stands for a comparison', () => {
  it('of constants names no input', () => {
    const smallest = node('unary', { value: '-', text: '-2147483648' }, num('2147483648'));

    expect(subjects(below(binary('-', smallest, num('1'))))).toEqual([
      '`-2147483648 - 1 < 0` does not compare the operands: the subtraction overflows',
    ]);
  });

  it('is no slip with an operand that cannot be read', () => {
    expect(subjects(below(binary('-', lambda, NONE)))).toEqual([]);
    expect(subjects(binary('-', lambda, NONE), JAVA, 'compare(int,int)')).toEqual([]);
  });

  it.each(['||', '&&'])('is reported once when a chain of %s repeats it', (operator) => {
    const repeated = binary(operator, below(binary('-', a, b)), below(binary('-', a, b)));

    expect(subjects(binary(operator, repeated, lambda))).toEqual([
      '`a - b < 0` does not compare the operands: the subtraction overflows for a = N, b = N',
    ]);
  });

  it('is a slip when a comparison method returns it', () => {
    expect(subjects(binary('-', a, b), JAVA, 'A.compare(int,int)')).toEqual([
      '`a - b` is not a valid comparison result: the subtraction overflows for a = N, b = N',
    ]);
    expect(subjects(binary('-', a, b))).toEqual([]);
  });
});

describe('an absolute value as a bucket', () => {
  it('is a slip unless its argument cannot be read', () => {
    expect(subjects(binary('%', absolute(a), num('8')))).toHaveLength(1);
    expect(subjects(binary('%', absolute(lambda), num('8')))).toEqual([]);
  });
});

describe('the widths a difference has', () => {
  const cast = (type: FlowNode, value: FlowNode) =>
    node('expression', { value: 'cast', text: 'cast' }, type, value);
  const differs = (left: FlowNode, file = JAVA, type?: string) =>
    subjects(below(binary('-', left, b)), file, 'f()', type).length > 0;

  it.each([
    ['a Java cast to a type', cast(node('type', { value: 'int' }), a), JAVA, 'int', true],
    ['a Java cast to something that is no type', cast(local('T'), a), JAVA, 'int', false],
    ['a Kotlin cast to Char', cast(node('type', { value: 'char' }), a), KOTLIN, 'Int', false],
    ['a conversion of a typed value', call(member(a, 'toLong')), KOTLIN, 'Long', true],
    [
      'a conversion of a value of unknown type',
      call(member(local('y'), 'toLong')),
      KOTLIN,
      'Int',
      false,
    ],
    [
      'a limit without source text',
      node('member', { value: 'MIN_VALUE' }, free('Integer')),
      JAVA,
      'int',
      true,
    ],
    ['a Go sum with a hexadecimal number', binary('+', a, num('0x1f')), GO, 'int', true],
    ['a Go sum with a fraction', binary('+', a, num('1.5')), GO, 'int', false],
    ['a Go member of unknown size', member(a, 'y'), GO, 'int', false],
    [
      'a Go negation of a truth value',
      node('unary', { value: '!', text: '!a' }, a),
      GO,
      'int',
      false,
    ],
  ])('are known or not for %s', (_name, left, file, type, expected) => {
    expect(differs(left, file, type)).toBe(expected);
  });
});

describe('a file of a language without fixed widths', () => {
  it('has no slips', () => {
    expect(subjects(below(binary('-', a, b)), 'app/a.py')).toEqual([]);
    expect(subjects(below(binary('-', a, b)), JAVA)).toHaveLength(1);
  });
});
