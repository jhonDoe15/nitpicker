import { describe, expect, it } from 'vitest';
import { fieldOf, listOf } from '../../../../../../../../shared/values/readers.mts';
import {
  file,
  fn,
  importOf,
  klass,
  parameter,
  type Loose,
} from '../../test-support/spring-test-facts.mts';
import { argument } from '../../../test-support/loose-facts.mts';
import { lockedScope, overloads } from '../../spring-scopes.mts';
import { nameResolver, stringValues, typeArguments } from '../../spring-names.mts';
import { ASPECT, DATA_REPOSITORIES } from '../../spring-types.mts';
import type { SourceFile, SpringView } from '../../typed/spring-shapes.mts';
import { componentOf, elementOf, memberOf } from '../member-types.mts';
import {
  adviceTargets,
  projectContext,
  projectFunctions,
  reachesType,
  metaAnnotated,
} from '../project-types.mts';
import { bodyConstraints } from '../../web/body-constraints.mts';
import { BODY_STATUS } from '../../../validation/constraint-names.mts';
import { springViews } from '../spring-view.mts';

function isSpringView(value: unknown): value is SpringView {
  return fieldOf(value, 'memo') !== undefined && fieldOf(value, 'chain') !== undefined;
}

function isSource(value: unknown): value is SourceFile {
  return fieldOf(value, 'classes') !== undefined;
}

function source(overrides: Loose): SourceFile {
  const facts: unknown = file({ scopes: [], invocations: [], ...overrides });
  if (!isSource(facts)) {
    throw new Error('expected facts of a source file');
  }
  return facts;
}

function anyView(): SpringView {
  const facts = source({});
  const found: unknown = Reflect.apply(springViews, undefined, [
    { files: [facts], projectFiles: [facts], projectRoot: '/nonexistent' },
  ]);
  const view = listOf(found).find(isSpringView);
  if (view === undefined) {
    throw new Error('expected a view');
  }
  return view;
}

function contextOf(overrides: Loose) {
  const facts = source(overrides);
  return projectContext({
    projectFiles: [facts],
    declared: new Set(facts.classes.map(({ qualified }) => `demo.${qualified}`)),
    projectRoot: '/nonexistent',
    javaRoots: [],
  });
}

describe('the members of Kotlin library types', () => {
  it.each([
    { type: 'Map', expected: 'Map.Entry<Any,Any>' },
    { type: 'List<Order>', expected: 'Order' },
  ])('reads the element of $type', ({ type, expected }) => {
    expect(elementOf(type)).toBe(expected);
  });

  it.each([
    { type: undefined, position: 1, expected: undefined },
    { type: 'IndexedValue<Order>', position: 1, expected: 'Int' },
    { type: 'IndexedValue<Order>', position: 2, expected: 'Order' },
    { type: 'Pair<A,B>', position: 3, expected: undefined },
    { type: 'List<Order>', position: 1, expected: 'Order' },
    { type: 'Order', position: 1, expected: undefined },
  ])('destructures $type at $position', ({ type, position, expected }) => {
    expect(componentOf(type, position)).toBe(expected);
  });

  it.each([
    { owner: 'Map', member: 'keys', expected: 'Set<Any>' },
    { owner: 'Map', member: 'values', expected: 'Collection<Any>' },
    { owner: 'Map', member: 'entries', expected: 'Set<Map.Entry<Any,Any>>' },
    { owner: 'Page', member: 'content', expected: 'List<Any>' },
    { owner: 'Pair<A,B>', member: 'second', expected: 'B' },
    { owner: 'Order', member: 'content', expected: undefined },
  ])('reads $member of $owner', ({ owner, member, expected }) => {
    expect(memberOf(anyView(), owner, member)).toBe(expected);
  });
});

describe('types that a Kotlin project declares', () => {
  const contract = (index: number): Loose =>
    klass(`Level${String(index)}`, {
      kind: 'interface',
      supers: [`Level${String(index + 1)}`, `Side${String(index)}`],
    });
  const deep = Array.from({ length: 70 }, (_, index) => contract(index));

  it('stops searching supertypes after its limit', () => {
    const context = contextOf({ classes: deep });
    const resolve = nameResolver(source({}), context.declared);
    const targets = new Set(['demo.Level69']);

    expect(reachesType(context, { resolve, text: 'Level0', targets })).toBe(false);
    expect(reachesType(context, { resolve, text: undefined, targets: DATA_REPOSITORIES })).toBe(
      false,
    );
  });

  it('finds a function that a superclass declares', () => {
    const context = contextOf({
      classes: [klass('Child', { supers: ['Parent', 'Parent', 'Missing'] }), klass('Parent')],
      functions: [fn('save', { owner: 'Parent' })],
    });

    expect(projectFunctions(context, ['demo.Child'], 'save').map(({ owner }) => owner)).toEqual([
      'Parent',
    ]);
    expect(projectFunctions(context, ['demo.Child'], 'gone')).toEqual([]);
  });

  it('gives up on a chain of superclasses that is too long', () => {
    const classes = Array.from({ length: 80 }, (_, index) =>
      klass(`Base${String(index)}`, { supers: [`Base${String(index + 1)}`] }),
    );
    const context = contextOf({ classes, functions: [fn('save', { owner: 'Base79' })] });

    expect(projectFunctions(context, ['demo.Base0'], 'save')).toEqual([]);
  });

  it('follows a meta annotation that records no type', () => {
    const context = contextOf({
      classes: [klass('Marker', { kind: 'annotation', annotations: [{ name: 'demo.Traced' }] })],
    });
    const resolve = nameResolver(source({}), context.declared);

    expect(metaAnnotated(context, resolve('Marker'), new Set(['demo.Traced']))).toBe(true);
  });

  it('reads no constraints from a request body without a type', () => {
    expect(bodyConstraints(anyView(), undefined)).toBe(BODY_STATUS.unconstrained);
  });

  it('reads the annotations that advice pointcuts name', () => {
    const around = {
      name: 'org.aspectj.lang.annotation.Around',
      arguments: [{ text: '"@annotation(audited) && @annotation(demo.Traced)"' }],
    };
    const context = contextOf({
      classes: [klass('Audit', { annotations: [{ name: [...ASPECT][0], arguments: [] }] })],
      functions: [
        fn('record', {
          owner: 'Audit',
          annotationEntries: [around],
          parameters: [{ name: 'audited', type: 'demo.Audited', line: 1 }],
        }),
      ],
    });

    expect([...adviceTargets(context)]).toEqual(['demo.Audited', 'demo.Traced']);
  });
});

describe('Kotlin names and their candidates', () => {
  it('prefers the declared type of a star-imported package over the built-in one', () => {
    const imports = [importOf('shop', { all: true })];
    const resolve = nameResolver(source({ imports }), new Set(['shop.Order']));

    expect(resolve('Order')).toEqual(['shop.Order']);
  });

  it('reads no type arguments or strings from a missing text', () => {
    expect(typeArguments(undefined)).toEqual([]);
    expect(stringValues(undefined)).toEqual([]);
  });
});

describe('Kotlin overloads and locks', () => {
  it('picks the Long overload for a Long literal', () => {
    const named = ['Long', 'String'].map((type) =>
      fn('pay', { parameters: [parameter('a', type)] }),
    );
    const call = { name: 'pay', line: 2, scope: 1, arguments: [argument('5L')] };
    const found: unknown = Reflect.apply(overloads, undefined, [anyView(), call, named]);

    expect(found).toEqual([named[0]]);
  });

  it('finds no lock around code outside a function', () => {
    expect(lockedScope(anyView(), undefined)).toBe(false);
  });
});
