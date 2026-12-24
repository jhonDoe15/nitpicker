import { describe, expect, it } from 'vitest';
import type { AlignState, UsedTypeHole } from '../../extract-types.mts';
import { nameTypeHoles, typeStep } from '../../extract/holes/type-holes.mts';
import { javaParsing, nodesOf } from '../../test-support/in-process/java-nodes.mts';
import { present } from '../../tree/nodes.mts';

const { parseJava } = await javaParsing();

const DIFFERENT = 'the copies use different types';

const TYPE = 'type';
const TIMES = 'List<Time>';
const ARRAY = 'Time[]';
const TIME = 'Time';
const DATE = 'Date';
const PRIMITIVE = 'int';

function fieldType(declaration: string) {
  const root = parseJava(`class C { ${declaration} value; }`);
  return present(present(nodesOf(root, 'field_declaration')[0]).childForFieldName(TYPE));
}

function caught(types: string) {
  const root = parseJava(`class C { void f() { try {} catch (${types} failure) {} } }`);
  return present(nodesOf(root, 'catch_type')[0]);
}

function stepped(first: ReturnType<typeof fieldType>, second: ReturnType<typeof fieldType>) {
  const state: AlignState = {
    forward: new Map(),
    backward: new Map(),
    holes: new Map(),
    typeSites: new Set(),
    pending: [],
  };
  const problem = typeStep(state, first, second);
  const holes = [...state.holes.values()].map(({ occurrences }) =>
    occurrences.map(({ a, b }) => [a.text, b.text]),
  );
  return { problem, holes };
}

describe('the types of two copies', () => {
  it.each([
    ['names', TIME, DATE, [[TIME, DATE]]],
    ['generic arguments', TIMES, 'List<Date>', [[TIME, DATE]]],
    ['array elements', ARRAY, 'Date[]', [[TIME, DATE]]],
  ])('differ in %s that a parameter can stand for', (_name, first, second, pair) => {
    expect(stepped(fieldType(first), fieldType(second))).toEqual({
      problem: undefined,
      holes: [pair],
    });
  });

  it('gives each caught exception its own parameter', () => {
    expect(stepped(caught('A | B'), caught('C | D'))).toEqual({
      problem: undefined,
      holes: [[['A', 'C']], [['B', 'D']]],
    });
  });

  it('records nothing for equal types', () => {
    expect(stepped(fieldType(PRIMITIVE), fieldType(PRIMITIVE))).toEqual({
      problem: undefined,
      holes: [],
    });
  });

  it.each([
    ['another raw type', fieldType(TIMES), fieldType('Set<Time>')],
    ['another number of arguments', fieldType('Map<A, B>'), fieldType('Map<C>')],
    ['another array depth', fieldType(ARRAY), fieldType('Date[][]')],
    ['another shape', fieldType(TIMES), fieldType(ARRAY)],
    ['other primitives', fieldType(PRIMITIVE), fieldType('long')],
    ['another number of exceptions', caught('A | B'), caught('C | D | E')],
  ])('cannot be shared when they have %s', (_name, first, second) => {
    expect(stepped(first, second)).toEqual({ problem: DIFFERENT, holes: [] });
  });
});

function hole(usage: UsedTypeHole['usage']): UsedTypeHole {
  return { key: usage, kind: TYPE, occurrences: [], kinds: [], usage };
}

describe('the names of type parameters', () => {
  it('numbers exceptions apart from other types and skips taken names', () => {
    const holes = [hole(TYPE), hole('exception'), hole(TYPE)];

    expect(nameTypeHoles(holes, new Set(['T', 'E']))?.map(({ name }) => name)).toEqual([
      'U',
      'E2',
      'V',
    ]);
  });

  it('gives up when no name is left', () => {
    const taken = new Set(['E', 'E2', 'E3', 'E4', 'E5', 'E6', 'E7', 'E8', 'E9', 'E10']);

    expect(nameTypeHoles([hole('exception')], taken)).toBe(undefined);
  });
});
