import { describe, expect, it } from 'vitest';
import { modelledTree } from './annotate.mts';
import { binary, call, free, local, member, node, num, str } from '../test-support/flow-nodes.mts';
import type { FlowNode, ModelScope } from '../typed/decided-types.mts';

const NOWHERE = {
  types: new Map<string, string>(),
  getters: new Set<string>(),
  owner: undefined,
  python: false,
  kotlin: false,
  go: false,
  resolver: undefined,
};
const PYTHON: ModelScope = { ...NOWHERE, python: true, types: new Map([['s', 'str']]) };
const GO: ModelScope = { ...NOWHERE, go: true };

const s = local('s');
const other = local('o');
const method = (owner: FlowNode, name: string, ...args: FlowNode[]): FlowNode =>
  call(member(owner, name), ...args);

function modelOf(scope: ModelScope, expression: FlowNode): string | undefined {
  return modelledTree(expression, scope).model;
}

describe('value models of Python builtins and string searches', () => {
  it.each([
    ['len(s)', call(free('len'), s), 'size'],
    ['abs(s)', call(free('abs'), s), 'absolute'],
    ['s.find("a")', method(s, 'find', str('a')), 'index'],
    ['s.rfind("a")', method(s, 'rfind', str('a')), 'index'],
    ['find on an unknown type', method(other, 'find', str('a')), undefined],
    ['find on a call result', method(call(free('f'), s), 'find', str('a')), undefined],
    ['another string method', method(s, 'count', str('a')), undefined],
    ['a local function called len', call(local('len'), s), undefined],
    ['len with two arguments', call(free('len'), s, s), undefined],
    ['the Go builtin cap', call(free('cap'), s), undefined],
  ])('reads %s', (_name, expression, expected) => {
    expect(modelOf(PYTHON, expression)).toBe(expected);
  });
});

describe('value models of Go builtins and searches', () => {
  const strings = free('strings');
  const slices = free('slices');

  it.each([
    ['len(s)', call(free('len'), s), 'size'],
    ['cap(s)', call(free('cap'), s), 'size'],
    ['strings.Index', method(strings, 'Index', s, s), 'index'],
    ['strings.IndexAny', method(strings, 'IndexAny', s, s), 'index'],
    ['bytes.LastIndexFunc', method(free('bytes'), 'LastIndexFunc', s, s), 'index'],
    ['slices.Index', method(slices, 'Index', s, s), 'index'],
    ['slices.IndexFunc', method(slices, 'IndexFunc', s, s), 'index'],
    ['slices.IndexByte, which does not exist', method(slices, 'IndexByte', s, s), undefined],
    ['strings.Split', method(strings, 'Split', s, s), undefined],
    ['a local called strings', method(local('strings'), 'Index', s, s), undefined],
    ['the Python builtin abs', call(free('abs'), s), undefined],
    ['a search on a value', method(call(free('f')), 'Index', s), undefined],
  ])('reads %s', (_name, expression, expected) => {
    expect(modelOf(GO, expression)).toBe(expected);
  });
});

describe('value models of getters and sizes on the JVM', () => {
  const owned: ModelScope = { ...NOWHERE, owner: 'Box', getters: new Set(['Box#getSize']) };

  it('finds a getter called on this', () => {
    const own = method(node('this', { text: 'this' }), 'getSize');

    expect(modelOf(owned, own)).toBe('stable');
    expect(modelOf(NOWHERE, own)).toBeUndefined();
  });

  it('takes the absolute value of a floating-point literal only as never negative', () => {
    const abs = (value: string): FlowNode => method(free('Math'), 'abs', num(value));

    expect([abs('2.0'), abs('2')].map((node) => modelOf(NOWHERE, node))).toEqual([
      'absolute',
      undefined,
    ]);
  });

  it('turns a Kotlin emptiness test into a size comparison without source text', () => {
    const scope: ModelScope = { ...NOWHERE, kotlin: true, types: new Map([['s', 'String']]) };
    const emptiness = node('call', {}, member(s, 'isEmpty'));
    const size: FlowNode = {
      kind: 'member',
      value: 'length',
      model: 'size',
      children: [s],
    };

    expect(modelledTree(emptiness, scope)).toEqual({
      kind: 'binary',
      value: '==',
      children: [size, { kind: 'literal', literal: 'number', value: '0', children: [] }],
    });
  });

  it('leaves a comparison as it is', () => {
    const compared = binary('<', s, num('1'));

    expect(modelledTree(compared, NOWHERE)).toEqual(compared);
  });
});

describe('value models of calls that carry no source text', () => {
  const bare: FlowNode = { kind: 'name', value: 'len', binding: 'free', children: [] };

  it('knows a Python builtin by its name', () => {
    expect(modelOf(PYTHON, call(bare, s))).toBe('size');
  });

  it.each([
    ['the qualified `kotlin.math.abs`', member(free('kotlin.math'), 'abs'), 'absolute'],
    ['a bare `abs`', free('abs'), 'absolute'],
    ['another member named `abs`', member(free('x'), 'abs'), undefined],
  ])('reads %s of a Kotlin float', (_name, callee, expected) => {
    expect(modelOf({ ...NOWHERE, kotlin: true }, call(callee, num('2.0')))).toBe(expected);
  });
});
