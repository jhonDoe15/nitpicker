import { describe, expect, it } from 'vitest';
import {
  file,
  fn,
  importOf,
  klass,
  parameter,
  type Loose,
} from '../../../test-support/loose-facts.mts';
import { springViews } from '../../test-support/spring-test-facts.mts';

const ITEMS = 'List<Item>';
const ANY_LIST = 'List<Any>';

const SOURCE = file({
  file: 'Calls.kt',
  imports: [
    importOf('org.springframework.data.repository.CrudRepository'),
    importOf('jakarta.persistence.EntityManager'),
    importOf('jakarta.persistence.TypedQuery'),
  ],
  classes: [
    klass('Item', {
      primaryParameters: [
        parameter('tags', 'List<String>', { property: 'val' }),
        parameter('name', 'String', { property: 'val' }),
      ],
    }),
    klass('Orders', { kind: 'interface', supers: ['CrudRepository<Item, Long>'] }),
  ],
  functions: [fn('outer', { owner: '', line: 30, returnType: 'Long' })],
  properties: [],
  scopes: [
    { id: 1, k: 'class', qualified: 'Item', name: 'Item', line: 1 },
    { id: 2, k: 'fun', name: 'load', parent: 1, line: 2 },
    { id: 3, k: 'fun', name: 'top', line: 20 },
  ],
  invocations: [],
  locals: [
    { name: 'items', scope: 2, line: 2, type: ITEMS },
    { name: 'raw', scope: 2, line: 2, type: 'List' },
    { name: 'byId', scope: 2, line: 2, type: 'Map<Long, Item>' },
    { name: 'item', scope: 2, line: 2, type: 'Item' },
    { name: 'orders', scope: 2, line: 2, type: 'Orders' },
    { name: 'entities', scope: 2, line: 2, type: 'EntityManager' },
    { name: 'query', scope: 2, line: 2, type: 'TypedQuery<Item>' },
  ],
});

function typeOf(text: string, scope = 2): unknown {
  const [view] = springViews({
    files: [SOURCE],
    projectFiles: [SOURCE],
    projectRoot: '/nonexistent',
    javaRoots: [],
  });
  const found: Loose | undefined = view;
  return found === undefined ? undefined : view?.typeOf(scope, text);
}

describe('types of calls on collections', () => {
  it.each([
    ['items.flatMap { it.tags }', 'List<String>'],
    ['items.flatMap { it.name }', ANY_LIST],
    ['items.map { other.name }', ANY_LIST],
    ['items.map { it.missing.name }', ANY_LIST],
    ['items.mapNotNull { it }', ITEMS],
    ['raw.first()', 'Any'],
    ['items.get(0)', 'Item'],
    ['byId.get(1)', 'Item'],
    ['byId.mapKeys { it.key }', 'Map<Any,Item>'],
    ['items.count()', undefined],
    ['items.filter { it.live }', ITEMS],
  ])('types %s', (text, type) => {
    expect(typeOf(text)).toBe(type);
  });
});

describe('types of calls without a typed receiver', () => {
  it.each([
    ['Lists.partition(ids, 5)', 'List<List<Any>>'],
    ['java.util.ArrayList<Long>()', 'java.util.ArrayList<Long>'],
    ['java.util.ArrayList()', 'java.util.ArrayList'],
    ['unknown.toList()', ANY_LIST],
    ['unknown.save()', undefined],
    ['buildList { }', ANY_LIST],
    ['listOf(1)', 'List'],
    ['Widget<Int>()', 'Widget<Int>'],
    ['outer()', 'Long'],
    ['Widget()', 'Widget'],
    ['absent()', undefined],
  ])('types %s', (text, type) => {
    expect(typeOf(text)).toBe(type);
  });
});

describe('types of calls on project values', () => {
  it.each([
    ['item.toList()', ANY_LIST],
    ['item.describe()', undefined],
    ['orders.findAll(pageable)', 'Page<Any>'],
    ['orders.findAll()', ANY_LIST],
    ['orders.count()', undefined],
    ['item.also { }', 'Item'],
    ['entities.createQuery(text)', 'jakarta.persistence.Query'],
    ['query.setMaxResults(1)', 'TypedQuery<Item>'],
  ])('types %s', (text, type) => {
    expect(typeOf(text)).toBe(type);
  });

  it('finds a top-level function outside any class', () => {
    expect(typeOf('outer()', 3)).toBe('Long');
  });
});
