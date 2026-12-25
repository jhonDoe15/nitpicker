import { describe, expect, it } from 'vitest';
import { file, klass, parameter, property } from '../../test-support/spring-test-facts.mts';
import { relations } from '../entity-relations.mts';
import { javaSupers } from '../java-source.mts';
import type { ProjectContext, SourceFile } from '../spring-shapes.mts';

function isSource(value: unknown): value is SourceFile {
  return typeof value === 'object' && value !== null && 'classes' in value;
}

describe('the relations of Kotlin entities', () => {
  const entity = (name: string, supers: string[] = []) =>
    klass(name, { supers, annotations: [{ name: 'Entity', arguments: [] }] });
  const facts: unknown = file({
    classes: [
      klass('Order', {
        supers: ['demo.Missing', 'demo.Base<Long>'],
        primaryParameters: [parameter('buyer', 'Customer', { property: 'val' })],
      }),
      entity('Base'),
      entity('Loop', ['Loop']),
      entity('Twin'),
      klass('demo.Twin', { name: 'Twin' }),
    ],
    properties: [
      property('lines', 'Base', {
        type: 'List<Line>',
        annotationEntries: [{ name: 'OneToMany', arguments: [] }],
      }),
      property('draft', 'Base', { type: undefined, initializer: 'Draft' }),
      property('blank', 'Base', { type: undefined }),
    ],
  });
  const relationOf = relations(isSource(facts) ? [facts] : []);

  it.each([
    { entity: 'Order', field: 'buyer', expected: { many: false, target: 'Customer' } },
    { entity: 'Order', field: 'lines', expected: { many: true, target: 'Line' } },
    { entity: 'Order', field: 'draft', expected: { many: false, target: 'Draft' } },
    { entity: 'Order', field: 'blank', expected: { many: false, target: '' } },
    { entity: 'Order', field: 'gone', expected: undefined },
    { entity: 'Loop', field: 'gone', expected: undefined },
    { entity: 'Twin', field: 'lines', expected: undefined },
  ])('reads $entity.$field', ({ entity: owner, field, expected }) => {
    expect(relationOf(owner, field)).toEqual(expected);
  });
});

describe('the supertypes of a Java interface', () => {
  const source = [
    'import demo.base.Audited;',
    'interface Orders extends Audited, demo.other.Named, CrudRepository<Order> {}',
  ].join('\n');
  const context = (text: string | undefined): ProjectContext => ({
    projectFiles: [],
    classes: new Map(),
    resolvers: new Map(),
    declared: new Set(),
    projectRoot: '/nonexistent',
    javaRoots: [],
    javaSource: () => text,
    converted: () => new Set(),
    advised: () => new Set(),
    reachCache: () => new Map(),
  });

  it('reads qualified, imported and unimported names', () => {
    expect(javaSupers(context(source), 'demo.Orders')).toEqual([
      { name: 'demo.base.Audited', exact: true },
      { name: 'demo.other.Named', exact: true },
      { name: 'org.springframework.data.repository.CrudRepository', exact: false },
      { name: 'demo.CrudRepository', exact: false },
    ]);
  });

  it.each([
    ['type arguments', 'interface Orders extends CrudRepository<Order, Long> {}'],
    ['a comment', 'interface Orders /* id -> order */ extends CrudRepository<Order, Long> {}'],
    ['nested ones', 'interface Orders extends CrudRepository<Order, Map<Long, List<Id>>> {}'],
    [
      'a bounded type parameter',
      'interface Orders<T extends Base, I> extends CrudRepository<T, I> {}',
    ],
    [
      'a permits clause',
      'sealed interface Orders extends CrudRepository<Order, Long> permits Big, Small {}',
    ],
  ])('splits the list at the top level only, with %s', (_form, text) => {
    expect(javaSupers(context(text), 'demo.Orders').map(({ name }) => name)).toEqual([
      'org.springframework.data.repository.CrudRepository',
      'demo.CrudRepository',
    ]);
  });

  it.each([undefined, 'interface Orders {}', 'class Orders {}'])(
    'reads none from the source %s',
    (text) => {
      expect(javaSupers(context(text), 'demo.Orders')).toEqual([]);
    },
  );
});
