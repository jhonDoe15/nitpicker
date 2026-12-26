import { describe, expect, it } from 'vitest';
import { fn, klass, parameter, property, type Loose } from '../../../test-support/loose-facts.mts';
import { scope, sourceFile } from '../../test-support/spring-test-facts.mts';
import { listOf } from '../../../../../../../../shared/values/readers.mts';
import { collectionFetches } from '../fetches.mts';
import { annotation, imported, reportedBy } from './test-support/data-findings.mts';

const PERSISTENCE = 'jakarta.persistence';
const DATA = 'org.springframework.data.jpa.repository';
const ROOT = `${PERSISTENCE}.criteria.Root`;
const ENTITY = `${PERSISTENCE}.Entity`;
const ORDER = 'Order';
const FETCH = 'fetch';
const TWO_PATHS = '["items", "tags"]';
const CUSTOMER = 'Customer';
const ITEMS = 'items';
const TAGS = 'tags';
const MANY = 'OneToMany';
const ADDRESSES = 'addresses';
const GIVEN = 'given';
const ROOT_VALUE = 'root';
const UNROOTED = 'empty';
const QUERY = 'query';
const FROM = 'from';

function related(name: string, owner: string, type: string, mapping: string): Loose {
  return property(name, owner, {
    type,
    annotationEntries: [annotation(`${PERSISTENCE}.${mapping}`)],
  });
}

function fetched(overrides: Loose & { classes?: Loose[] }): string[] {
  const { classes = [], properties = [], ...rest } = overrides;
  const source = sourceFile({
    imports: imported(
      ENTITY,
      ROOT,
      `${PERSISTENCE}.NamedQueries`,
      `${PERSISTENCE}.NamedEntityGraph`,
      `${DATA}.EntityGraph`,
    ),
    classes: [
      klass(ORDER, { annotations: [annotation(ENTITY)] }),
      klass(CUSTOMER, { annotations: [annotation(ENTITY)] }),
      ...classes,
    ],
    properties: [
      related(ITEMS, ORDER, 'List<Item>', MANY),
      related(TAGS, ORDER, 'List<Tag>', MANY),
      related('customer', ORDER, CUSTOMER, 'ManyToOne'),
      related(ADDRESSES, CUSTOMER, 'List<Address>', MANY),
      ...listOf(properties),
    ],
    ...rest,
  });
  return reportedBy([collectionFetches], source);
}

function invocation(name: string, line: number, overrides: Loose = {}): Loose {
  return { name, line, scope: 1, arguments: [], ...overrides };
}

function fetch(field: string, line: number, overrides: Loose = {}): Loose {
  return invocation(FETCH, line, { arguments: [{ text: `"${field}"` }], ...overrides });
}

function criteria(invocations: Loose[]): string[] {
  return fetched({
    functions: [fn('load', { parameters: [parameter(GIVEN, 'Root<Order>')] })],
    scopes: [scope(1, 'fun', { name: 'load', line: 1 })],
    invocations,
  });
}

const from = (line: number) =>
  invocation(FROM, line, {
    receiver: QUERY,
    arguments: [{ text: 'Order::class.java' }],
    assignedTo: ROOT_VALUE,
  });

describe('JpaMultipleCollectionFetch through the criteria API', () => {
  const reported = (line: number) => [`JpaMultipleCollectionFetch:load.fetch @${String(line)}`];

  it('follows a fetch chained on another fetch from the root', () => {
    expect(
      criteria([
        from(2),
        fetch(ITEMS, 3, { receiver: ROOT_VALUE }),
        fetch(ADDRESSES, 4, { receiver: 'root.fetch<Order, Customer>("customer")' }),
      ]),
    ).toEqual(reported(4));
  });

  it('follows a fetch on a value that holds an earlier fetch', () => {
    expect(
      criteria([
        from(2),
        fetch('customer', 3, { receiver: ROOT_VALUE, assignedTo: 'buyer' }),
        fetch(ITEMS, 4, { receiver: ROOT_VALUE }),
        fetch(ADDRESSES, 5, { receiver: 'buyer' }),
      ]),
    ).toEqual(reported(5));
  });

  it('takes the entity from the declared type of a root passed in', () => {
    expect(
      criteria([fetch(ITEMS, 3, { receiver: GIVEN }), fetch(TAGS, 4, { receiver: GIVEN })]),
    ).toEqual(reported(4));
  });

  it('ignores fetches whose start or root it cannot tell', () => {
    expect(
      criteria([
        invocation(FROM, 2, { receiver: QUERY, assignedTo: UNROOTED }),
        invocation(FROM, 3, { receiver: QUERY, arguments: [{ text: 'Order::class' }] }),
        fetch(ITEMS, 4, { receiver: 'loader' }),
        fetch(TAGS, 5, { receiver: 'loader.fetch("items")' }),
        fetch(ITEMS, 6, { receiver: UNROOTED }),
        fetch(TAGS, 7, { receiver: UNROOTED }),
      ]),
    ).toEqual([]);
  });
});

describe('JpaMultipleCollectionFetch in declared queries and graphs', () => {
  const graphed = (owner: Loose) =>
    fetched({
      classes: [owner],
      functions: [
        fn('findFull', {
          owner: 'Orders',
          line: 4,
          hasBody: false,
          annotationEntries: [annotation(`${DATA}.EntityGraph`, { attributePaths: TWO_PATHS })],
        }),
      ],
    });

  it('needs a repository to know which entity an entity graph loads', () => {
    expect(graphed(klass('Orders', { kind: 'interface' }))).toEqual([]);
  });

  it('reads each of several named queries on a class', () => {
    const named = annotation(`${PERSISTENCE}.NamedQueries`);
    const query = (name: string, jpql: string) => ({
      text: `NamedQuery(name = "${name}", query = "${jpql}")`,
    });
    const declared = klass('Archive', {
      line: 8,
      annotations: [
        {
          ...named,
          arguments: [
            query('one', 'select o from Order o join fetch o.items'),
            query('two', 'select o from Order o join fetch o.items join fetch o.tags'),
          ],
        },
      ],
    });

    expect(fetched({ classes: [declared] })).toEqual(['JpaMultipleCollectionFetch:Archive @8']);
  });

  it('reads a named entity graph on an entity only', () => {
    const graph = annotation(`${PERSISTENCE}.NamedEntityGraph`, {
      attributeNodes: '[NamedAttributeNode("items"), NamedAttributeNode("tags")]',
    });
    const cart = klass('Cart', { line: 9, annotations: [annotation(ENTITY), graph] });
    const plain = klass('Draft', { line: 12, annotations: [graph] });
    const properties = [ITEMS, TAGS].map((name) => related(name, 'Cart', 'List<Item>', MANY));

    expect(fetched({ classes: [cart, plain], properties })).toEqual([
      'JpaMultipleCollectionFetch:Cart @9',
    ]);
  });

  it('ignores a createQuery call that takes no query text', () => {
    expect(criteria([invocation('createQuery', 3, { receiver: 'builder' })])).toEqual([]);
  });
});
