import { describe, expect, it } from 'vitest';
import {
  binary,
  block,
  call,
  check,
  free,
  functionOf,
  local,
  member,
  node,
  NONE,
  num,
  str,
} from '../test-support/flow-nodes.mts';
import type { FlowNode } from '../typed/decided-types.mts';
import { decidedIn, decidedInUnits, typedFunction, unitOf } from '../test-support/decided-in.mts';

const PYTHON = 'app/rules.py';
const GO = 'app/rules.go';
const KOTLIN = 'src/A.kt';
const s = local('s');
const method = (owner: FlowNode, name: string, ...args: FlowNode[]): FlowNode =>
  call(member(owner, name), ...args);

function isNeverBelow(value: FlowNode, limit: string, file: string): boolean {
  const type = file === PYTHON ? 'str' : 'string';
  const tree = typedFunction({ s: type }, check(binary('<', value, num(limit)), 2));
  return decidedIn(tree, file).some(({ verdict }) => verdict === 'false');
}

function smallest(value: FlowNode, file: string): string | undefined {
  return ['0', '-1'].find((limit) => isNeverBelow(value, limit, file));
}

describe('the smallest value of Python builtins and string searches', () => {
  it.each([
    ['len(s)', call(free('len'), s), '0'],
    ['abs(s)', call(free('abs'), s), '0'],
    ['s.find("a")', method(s, 'find', str('a')), '-1'],
    ['s.rfind("a")', method(s, 'rfind', str('a')), '-1'],
    ['find on an unknown type', method(local('o'), 'find', str('a')), undefined],
    ['find on a call result', method(call(free('f'), s), 'find', str('a')), undefined],
    ['another string method', method(s, 'count', str('a')), undefined],
    ['a local function called len', call(local('len'), s), undefined],
    ['len with two arguments', call(free('len'), s, s), undefined],
    ['the Go builtin cap', call(free('cap'), s), undefined],
    [
      'len without source text',
      call({ ...node('name', { value: 'len' }), binding: 'free' }, s),
      '0',
    ],
  ])('of %s', (_name, value, expected) => {
    expect(smallest(value, PYTHON)).toBe(expected);
  });
});

describe('the smallest value of Go builtins and searches', () => {
  const strings = free('strings');
  const slices = free('slices');

  it.each([
    ['len(s)', call(free('len'), s), '0'],
    ['cap(s)', call(free('cap'), s), '0'],
    ['strings.Index', method(strings, 'Index', s, s), '-1'],
    ['strings.IndexAny', method(strings, 'IndexAny', s, s), '-1'],
    ['bytes.LastIndexFunc', method(free('bytes'), 'LastIndexFunc', s, s), '-1'],
    ['slices.Index', method(slices, 'Index', s, s), '-1'],
    ['slices.IndexFunc', method(slices, 'IndexFunc', s, s), '-1'],
    ['slices.IndexByte, which does not exist', method(slices, 'IndexByte', s, s), undefined],
    ['strings.Split', method(strings, 'Split', s, s), undefined],
    ['a local called strings', method(local('strings'), 'Index', s, s), undefined],
    ['the Python builtin abs', call(free('abs'), s), undefined],
    ['a search on a value', method(call(free('f')), 'Index', s), undefined],
  ])('of %s', (_name, value, expected) => {
    expect(smallest(value, GO)).toBe(expected);
  });
});

describe('the smallest value of an absolute value on the JVM', () => {
  it.each([
    ['the Java `Math.abs` of a float', method(free('Math'), 'abs', num('2.0')), 'src/A.java', '0'],
    [
      'the qualified `kotlin.math.abs`',
      call(member(free('kotlin.math'), 'abs'), num('2.0')),
      KOTLIN,
      '0',
    ],
    ['a bare Kotlin `abs`', call(free('abs'), num('2.0')), KOTLIN, '0'],
    ['another member named `abs`', call(member(free('x'), 'abs'), num('2.0')), KOTLIN, undefined],
  ])('of %s', (_name, value, file, expected) => {
    expect(smallest(value, file)).toBe(expected);
  });
});

describe('a getter called on this', () => {
  const size = node('return', {}, node('name', { value: 'size', binding: 'free' }));
  const twice = (name: string) => {
    const own = method(node('this', { text: 'this' }), name);
    const test = binary('>', own, num('3'));
    return functionOf(check(test, 2), check(test, 3));
  };
  const getter = (body: FlowNode) => ({
    ...unitOf(
      node('function', {}, NONE, node('parameters'), body),
      'src/Box.java',
      'Box.getSize()',
    ),
    final: true,
  });
  const found = (body: FlowNode) =>
    decidedInUnits([getter(body), unitOf(twice('getSize'), 'src/Box.java', 'Box.f()')]).map(
      ({ condition, verdict }) => `${condition} ${verdict}`,
    );

  it('returns the same value again when its body returns a field', () => {
    expect(found(block(size))).toEqual(['this.getSize() > 3 false']);
  });

  it('may return another value when it has no block body', () => {
    expect(found(NONE)).toEqual([]);
  });
});

describe('the emptiness test of a Kotlin string', () => {
  it('is a comparison of its length', () => {
    const empty = node('call', {}, member(s, 'isEmpty'));
    const length = binary('>', member(s, 'length'), num('0'));
    const tree = typedFunction({ s: 'String' }, check(empty, 2), check(length, 3));

    expect(decidedIn(tree, KOTLIN).map(({ condition, verdict }) => [condition, verdict])).toEqual([
      ['s.length > 0', 'true'],
    ]);
  });
});
