import { describe, expect, it } from 'vitest';
import { factsView, springFindings } from '../../test-support/spring-test-facts.mts';
import { file, fn, klass, parameter, type Loose } from '../../../test-support/loose-facts.mts';
import { findingFactory } from '../../../finding/review-finding.mts';
import { chainOf } from './loop-scopes.mts';
import type { InvocationFact } from '../../typed/spring-facts.mts';

const ORDER = 'Order';
const REPOSITORY = 'Orders';
const OWNER = 'Saver';
const FUNCTION = 'fun';
const HANDLER = 'handler';
const ITEM = 'item';
const ITEMS = 'items';
const MAP = 'map';
const REPOSITORY_FIELD = 'orders';
const PERSIST = 'persist';
const ROWS = 'rows';
const SAVE_ALL = 'saveAll';
const SESSION = 'session';
const MANIFEST = { spring: true, springClasspath: [] };
const ORDERS = 'List<Order>';
const SAVE_IN_LOOP = 'SpringDataNoSaveInLoop';
const HELPER = 'SpringDataSaveInLoopHelper';
const ROW_WRITE = 'SpringDataRowWriteInLoop';
const BATCH_OF_ONE = 'SpringDataBatchOfOne';

const scope = (id: number, k: string, rest: Loose = {}): Loose => ({ id, k, line: 1, ...rest });
const call = (at: number, name: string, rest: Loose = {}): Loose => ({
  line: 4,
  scope: at,
  name,
  arguments: [],
  ...rest,
});
const values = (...texts: string[]): Loose[] =>
  texts.map((text) => ({ text, spread: false, lambda: false }));

type Facts = {
  invocations: Loose[];
  scopes?: Loose[];
  locals?: Loose[] | undefined;
  helper?: Loose;
};

function findings({ invocations, scopes = [], locals, helper }: Facts): string[] {
  const source = file({
    imports: [
      { path: 'org.hibernate.Session', all: false },
      { path: 'jakarta.persistence.Query', all: false },
      { path: 'org.springframework.data.jpa.repository.JpaRepository', all: false },
    ],
    classes: [
      klass(REPOSITORY, { kind: 'interface', supers: ['JpaRepository'] }),
      klass(OWNER, {
        primaryParameters: [
          parameter(SESSION, 'Session', { property: true }),
          parameter(REPOSITORY_FIELD, REPOSITORY, { property: true }),
        ],
      }),
    ],
    functions: [
      fn('touch', { owner: REPOSITORY }),
      fn(SAVE_ALL, {
        owner: OWNER,
        line: 3,
        parameters: [
          parameter(ITEMS, ORDERS),
          parameter('batches', 'List<List<Order>>'),
          parameter('extra', ORDER),
          parameter('cached', 'Query'),
        ],
      }),
      ...(helper === undefined ? [] : [fn(PERSIST, { owner: OWNER, line: 10, ...helper })]),
    ],
    scopes: [
      scope(0, 'class', { name: OWNER, qualified: OWNER }),
      scope(1, FUNCTION, { parent: 0, name: SAVE_ALL, line: 3 }),
      scope(2, 'foreach', { parent: 1, range: ITEMS, params: [{ name: ITEM }] }),
      scope(9, FUNCTION, { parent: 0, name: PERSIST, line: 10 }),
      ...scopes,
    ],
    invocations: [
      ...(helper === undefined ? [] : [call(9, PERSIST, { receiver: SESSION })]),
      ...invocations,
    ],
    locals,
    catches: [],
    literals: [],
    nullReturns: [],
    exceptionUses: [],
    throws: [],
  });
  return springFindings([source], {
    finding: findingFactory(),
    manifest: MANIFEST,
    projectFiles: [source],
    projectRoot: '/nonexistent',
    javaRoots: [],
  }).map(({ location, rule }) => `${String(location.line)} ${rule}`);
}

const mapping = (qualifier: string | undefined, host: Loose[]): string[] =>
  findings({
    scopes: [scope(3, 'lambda', { parent: 1, host: MAP, qualifier })],
    invocations: [...host, call(3, PERSIST, { line: 5, receiver: SESSION })],
  });

describe('a save inside a mapping lambda', () => {
  it('is in a loop when the mapped value is a list', () => {
    expect(mapping(ITEMS, [])).toEqual([`5 ${SAVE_IN_LOOP}`]);
  });

  it('is not in a loop when the map call has no receiver or is not recorded', () => {
    expect(mapping(undefined, [call(1, MAP)])).toEqual([]);
    expect(mapping(undefined, [])).toEqual([]);
  });
});

describe('an update query run in a loop', () => {
  const update = call(2, 'executeUpdate', { receiver: 'cached', statement: true });

  it('is a row write on a query passed in, in a file with no locals', () => {
    expect(findings({ invocations: [update] })).toEqual([`4 ${ROW_WRITE}`]);
  });

  it('is a row write on a local query that no call created', () => {
    expect(
      findings({
        locals: [{ name: 'held', scope: 2, line: 3, type: 'Query' }],
        invocations: [{ ...update, receiver: 'held' }],
      }),
    ).toEqual([`4 ${ROW_WRITE}`]);
  });
});

describe('a function reference run over a list', () => {
  const each = (list: string, text: string) =>
    call(1, 'forEach', { receiver: list, arguments: values(text) });
  const persist = (type: string) => ({ parameters: [parameter(ITEM, type)] });

  it('follows a local that holds a reference without a receiver', () => {
    expect(
      findings({
        helper: persist(ORDER),
        locals: [{ name: HANDLER, scope: 1, line: 3 }],
        invocations: [call(1, PERSIST, { line: 3, reference: true }), each(ITEMS, HANDLER)],
      }),
    ).toEqual([`4 ${HELPER}`]);
  });

  it('stays silent on a name it cannot resolve in a file with no locals', () => {
    expect(findings({ helper: persist(ORDER), invocations: [each(ITEMS, HANDLER)] })).toEqual([]);
  });

  it('reports a helper over a list of lists only when the helper takes a list', () => {
    const over = (type: string) =>
      findings({ helper: persist(type), invocations: [each('batches', '::persist')] });

    expect(over(ORDERS)).toEqual([`4 ${HELPER}`]);
    expect(over(ORDER)).toEqual([]);
  });
});

describe('a writing helper called in a loop', () => {
  const passing = (helper: Loose, argument: Loose) =>
    findings({ helper, invocations: [call(2, PERSIST, { arguments: [argument] })] });
  const generic = (bound?: string) => ({
    parameters: [parameter(ITEM, 'T')],
    typeBounds: [{ name: 'T', bound }],
  });

  it.each([
    ['no bound', undefined, [`4 ${HELPER}`]],
    ['a collection bound', 'Iterable<Order>', [`4 ${HELPER}`]],
    ['a bound that is no collection', ORDER, []],
  ])('reads a type parameter with %s when a list is passed', (_, bound, expected) => {
    expect(passing(generic(bound), { text: ITEMS })).toEqual(expected);
  });

  it('matches a named argument to its parameter', () => {
    const helper = { parameters: [parameter(ITEM, ORDER)] };

    expect(passing(helper, { name: ITEM, text: ITEM })).toEqual([`4 ${HELPER}`]);
    expect(passing(helper, { name: ITEM, text: ITEMS })).toEqual([]);
  });

  it('reports a list extension called on a list', () => {
    expect(
      findings({
        helper: { receiver: ORDERS },
        invocations: [call(2, PERSIST, { receiver: ITEMS })],
      }),
    ).toEqual([`4 ${HELPER}`]);
  });
});

describe('a batch write of a local list given one add', () => {
  const batch = (added: string) =>
    findings({
      locals: [{ name: ROWS, scope: 2, line: 3, initializer: 'mutableListOf' }],
      invocations: [
        call(2, 'mutableListOf', { line: 3, assignedTo: ROWS }),
        call(2, 'add', { receiver: ROWS, arguments: values(added) }),
        call(2, SAVE_ALL, { line: 5, receiver: REPOSITORY_FIELD, arguments: values(ROWS) }),
      ],
    });

  it('is a batch of one when the added value has a known type', () => {
    expect(batch('extra')).toEqual([`5 ${BATCH_OF_ONE}`]);
  });

  it('is kept when the added value is unknown', () => {
    expect(batch('mystery')).toEqual([]);
  });

  it('is kept when the file records no locals', () => {
    expect(
      findings({
        invocations: [call(2, SAVE_ALL, { receiver: REPOSITORY_FIELD, arguments: values(ROWS) })],
      }),
    ).toEqual([]);
  });
});

describe('a row write whose result is dropped in a loop', () => {
  const dropped = (reference: string) =>
    findings({
      invocations: [
        call(2, 'let', {
          receiver: ITEM,
          arguments: values(reference),
          statement: true,
          after: ['toString'],
        }),
      ],
    });

  it('follows a chained reference only on a receiver known to return nothing', () => {
    expect(dropped('orders::touch')).toEqual([`4 ${ROW_WRITE}`]);
    expect(dropped('mystery::touch')).toEqual([]);
  });

  it('counts the last call of a lambda that is run in place', () => {
    expect(
      findings({
        scopes: [scope(3, 'lambda', { parent: 2 })],
        invocations: [
          call(3, 'touch', { receiver: REPOSITORY_FIELD, result: true, statement: true }),
        ],
      }),
    ).toEqual([`4 ${ROW_WRITE}`]);
  });
});

describe('the calls before a call in its chain', () => {
  it('takes the same-scope call whose receiver matches the most of the chain', () => {
    const filter = (receiver: string, after?: string[]): InvocationFact => ({
      line: 1,
      scope: 0,
      name: 'filter',
      receiver,
      arguments: [],
      after,
    });
    const nearest = filter('orders.all()', [MAP]);
    const start: InvocationFact = {
      line: 1,
      scope: 0,
      name: MAP,
      receiver: 'orders.all().filter { it.open }',
      arguments: [],
      previous: { name: 'filter', arguments: [] },
    };
    const view = factsView({
      scopes: [{ id: 0, k: FUNCTION, line: 1 }],
      invocations: [
        filter('orders.all()'),
        filter(REPOSITORY_FIELD, [MAP]),
        nearest,
        filter(REPOSITORY_FIELD, [MAP]),
        start,
      ],
    });

    expect(chainOf(view, view.file.invocations.at(-1))).toEqual([start, nearest]);
  });
});
