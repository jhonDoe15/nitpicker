import { describe, expect, it } from 'vitest';
import { factsView } from '../../test-support/spring-test-facts.mts';
import { comparatorReadsColumns, keyReadsColumns } from './column-reads.mts';
import type {
  Annotation,
  ClassFact,
  ParameterFact,
  PropertyFact,
} from '../../typed/spring-facts.mts';

const ORDER = 'Order';
const BASE = 'Base';

function annotation(name: string): Annotation {
  return { name, arguments: [] };
}

function entity(name: string, overrides: Partial<ClassFact> = {}): ClassFact {
  return {
    name,
    qualified: name,
    kind: 'class',
    line: 1,
    supers: [],
    annotations: [annotation('Entity')],
    primaryParameters: [],
    data: false,
    open: false,
    ...overrides,
  };
}

function column(name: string, type: string): ParameterFact {
  return { name, type, vararg: false, default: false, property: 'val', line: 1 };
}

function member(name: string, overrides: Partial<PropertyFact>): PropertyFact {
  return { name, owner: ORDER, line: 1, var: false, delegated: false, ...overrides };
}

const view = factsView({
  classes: [
    entity(ORDER, { supers: [BASE], primaryParameters: [column('total', 'Int')] }),
    entity(BASE, {
      annotations: [annotation('MappedSuperclass')],
      primaryParameters: [column('createdAt', 'Instant')],
    }),
  ],
  properties: [
    member('status', { initializer: 'Status' }),
    member('note', { type: 'String' }),
    member('cached', { type: 'Int', annotationEntries: [annotation('Transient')] }),
  ],
});

function keyReads(text: string): boolean {
  return keyReadsColumns(view, ORDER, { text });
}

describe('the columns a key lambda reads', () => {
  it.each([
    ['a column of the entity', '{ it.total }', true],
    ['a column of a mapped superclass', '{ it.createdAt }', true],
    ['a member marked transient', '{ it.cached }', false],
    ['a member of a property with no declared type', '{ it.status.length }', false],
    ['a member of a column that is no entity', '{ it.note.length }', false],
    ['a body with a nested lambda', '{ listOf({ it.total }).contains(1) }', false],
    ['a body with a member reference', '{ it.total::toString }', false],
    ['a body with a cast', '{ it.total as Int }', false],
  ])('answers for %s', (_, text, expected) => {
    expect(keyReads(text)).toBe(expected);
  });

  it('finds no column in a missing argument', () => {
    expect(keyReadsColumns(view, ORDER, undefined)).toBe(false);
    expect(comparatorReadsColumns(view, ORDER, undefined)).toBe(false);
  });
});

describe('the columns a comparator reads', () => {
  it.each([
    ['a reference to a column', 'compareBy(Order::total)', true],
    ['a reference to a transient member', 'compareBy(Order::cached)', false],
    ['the entity as a type argument', 'compareBy<Order>({ it.total })', true],
    ['a lambda that names nothing outside its braces', '{ first, second -> 0 }', false],
  ])('answers for %s', (_, text, expected) => {
    expect(comparatorReadsColumns(view, ORDER, { text })).toBe(expected);
  });
});
