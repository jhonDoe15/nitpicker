import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../../../shared/test-support/temp-projects.mts';
import type { Relation } from '../fetch-types.mts';
import { graphPaths, namedGraphPaths, stringsIn } from '../graph-texts.mts';
import { fieldRelation, jpqlFetches, resolvedFetches } from '../fetch-paths.mts';
import { collectionFetchAt, crossedFetchAt, fetchSource } from './fetch-sites.mts';
import { javaEntities } from './java-entities.mts';

const projectWith = useTempProjects('nitpicker-fetch-sites-');

function relationOf(entity: string, field: string): Relation | undefined {
  return entity === 'Order' ? { target: field, many: field !== 'customer' } : undefined;
}

function fetched(lines: readonly string[], line: number): string | undefined {
  return collectionFetchAt(fetchSource(lines.join('\n')), line, relationOf);
}

describe('collectionFetchAt', () => {
  it.each([
    [
      'a repository without the entity type',
      ['@EntityGraph(attributePaths = "items")', 'List<Order> all();'],
      1,
    ],
    [
      'an entity graph in a class',
      ['interface Orders {', '  @EntityGraph(attributePaths = "items")', '}'],
      2,
    ],
    ['a line past the end', ['em.createQuery("from Order o join fetch o.items");'], 9],
    ['a query held by an undeclared constant', ['em.createQuery(QUERY);'], 1],
    ['a criteria fetch outside any braces', ['root.fetch("items");'], 1],
  ])('finds nothing for %s', (_name, lines, line) => {
    expect(fetched(lines, line)).toBeUndefined();
  });

  it.each([
    [
      'a method with a metamodel attribute',
      ['class Q {', '  void m(Root<Order> root) {', '    root.fetch(Order_.items);', '  }', '}'],
      3,
      'root.items',
    ],
    [
      'a lambda in a field',
      [
        'class Q {',
        '  Specification<Order> s = (root, q, b) -> {',
        '    root.fetch("items");',
        '  };',
        '}',
      ],
      3,
      'root.items',
    ],
    [
      'a block in an initializer',
      ['class Q {', '  static {', '    Root<Order> r = null;', '    r.fetch("items");', '  }', '}'],
      4,
      'r.items',
    ],
    [
      'a query on the last line',
      ['em.createQuery("from Order o join fetch o.items");'],
      1,
      'Order.items',
    ],
  ])('reads %s', (_name, lines, line, key) => {
    expect(fetched(lines, line)).toBe(key);
  });

  it('reports no crossed fetch on a line without a site', () => {
    expect(crossedFetchAt(fetchSource('class A {}'), 1, relationOf)).toBeUndefined();
  });
});

describe('fetch path texts', () => {
  it('reads nothing from arguments without attribute paths', () => {
    expect([graphPaths('name = "x"'), stringsIn('"""\na""" "b"')]).toEqual([[], ['\na', 'b']]);
  });

  it('stops a subgraph that contains itself at three levels', () => {
    const graph =
      'attributeNodes = @NamedAttributeNode(value = "a", subgraph = "s"), ' +
      'subgraphs = @NamedSubgraph(name = "s", attributeNodes = @NamedAttributeNode(value = "b", subgraph = "s"))';

    expect(namedGraphPaths(graph)).toEqual([
      ['a'],
      ['a', 'b'],
      ['a', 'b', 'b'],
      ['a', 'b', 'b', 'b'],
    ]);
  });

  it('stops a join path at a field that is no relation', () => {
    const joins = jpqlFetches(
      'select o from shop.Order o join fetch o.unknown.items join fetch x.items',
    );

    expect([...resolvedFetches(joins, () => undefined)]).toEqual([]);
  });

  it('records a fetched path and not a plain join', () => {
    const joins = jpqlFetches('from Order o join o.customer c join fetch c.items');

    expect([
      ...resolvedFetches(joins, (_entity, field) => ({ target: field, many: true })),
    ]).toEqual([['Order.customer.items', true]]);
  });

  it('reads the element of a raw collection and of an annotated custom type', () => {
    expect([fieldRelation('List', []), fieldRelation('Bag<Item>', ['OneToMany'])]).toEqual([
      { many: true, target: '' },
      { many: true, target: 'Item' },
    ]);
  });
});

describe('javaEntities', () => {
  it('reads fields of classes with unbalanced or bodiless declarations', () => {
    const root = projectWith({});
    writeFileSync(path.join(root, 'A.java'), 'class A {\n  @Id;\n  Item item;\nclass Gone;\n');
    const { relationOf: read } = javaEntities(root, ['.']);

    expect([read('A', 'item'), read('A', 'Id'), read('Gone', 'item')]).toEqual([
      { many: false, target: 'Item' },
      undefined,
      undefined,
    ]);
  });
});
