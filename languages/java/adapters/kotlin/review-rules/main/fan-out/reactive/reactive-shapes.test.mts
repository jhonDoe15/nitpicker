import { describe, expect, it } from 'vitest';
import { hash as untypedHash } from '../../../../../../../../shared/rules/finding-parts.mts';
import { file, fn, importOf, type Loose } from '../../../spring/test-support/spring-test-facts.mts';
import { fanOutFindings } from '../fan-out.mts';
import { reactiveFanOutMessage } from './reactive-fan-out.mts';
import type { SourceFile } from '../../../spring/typed/spring-shapes.mts';

const hash: (text: string) => string = untypedHash;
const CLIENT = 'client';
const SEND = 'send';
const ITEMS = 'items';
const FLAT_MAP = 'flatMap';
const FROM = 'fromIterable';
const SOURCE_TEXT = `Flux.${FROM}(${ITEMS})`;

function isSource(value: unknown): value is SourceFile {
  return typeof value === 'object' && value !== null && 'file' in value;
}

function invocation(name: string, overrides: Loose = {}): Loose {
  return { name, scope: 1, line: 2, arguments: [], ...overrides };
}

const from = invocation(FROM, {
  receiver: 'Flux',
  arguments: [{ text: ITEMS }],
  after: [FLAT_MAP],
});
const flatMap = invocation(FLAT_MAP, {
  receiver: SOURCE_TEXT,
  arguments: [{ text: '{ send(it) }', lambda: true }],
});
const LOAD = { id: 1, k: 'fun', name: 'load', line: 1 };
const worker = { id: 2, k: 'lambda', host: FLAT_MAP, parent: 1, line: 2 };
const request = invocation(SEND, { receiver: CLIENT, scope: 2, line: 3 });

type Shape = { invocations: Loose[]; scopes?: Loose[]; functions?: Loose[] };

function reported({ invocations, scopes = [worker], functions = [] }: Shape) {
  const facts: unknown = file({
    file: 'Feed.kt',
    imports: [importOf('java.net.http.HttpClient')],
    classes: [],
    functions,
    properties: [],
    scopes: [...(scopes.some(({ id }) => id === 1) ? [] : [LOAD]), ...scopes],
    invocations,
    locals: [1, 2, 7].map((scope) => ({ name: CLIENT, scope, line: 1, type: 'HttpClient' })),
  });
  const files = isSource(facts) ? [facts] : [];
  return fanOutFindings({
    own: files,
    projectFiles: files,
    projectRoot: '/nonexistent',
    javaRoots: [],
  }).findings;
}

function messages(shape: Shape): string[] {
  return reported(shape).map(({ message }) => message);
}

function identities(shape: Shape): string[] {
  return reported(shape).map(({ identity }) => identity);
}

function operator(collection: string): string {
  return reactiveFanOutMessage({
    form: 'operator',
    operator: FLAT_MAP,
    collection,
    limit: 256,
    work: { call: `${CLIENT}.${SEND}`, kind: 'remote' },
  });
}

describe('reactive sources and operators', () => {
  it('reports flatMap over an iterable source', () => {
    expect(messages({ invocations: [from, flatMap, request] })).toEqual([operator(ITEMS)]);
  });

  it('names a long collection generically', () => {
    const long = 'repository.findEverythingThatWasEverStoredSoFar(limit)';
    const invocations = [
      { ...from, arguments: [{ text: long }] },
      { ...flatMap, receiver: `Flux.${FROM}(${long})` },
      request,
    ];

    expect(messages({ invocations })).toEqual([operator('the collection')]);
  });

  it.each([['a source without a collection', { ...from, arguments: [{ text: undefined }] }]])(
    'allows %s',
    (_, source) => {
      expect(messages({ invocations: [source, flatMap, request] })).toEqual([]);
    },
  );

  it('reads a toFlux on a value of unknown type as a collection', () => {
    const invocations = [
      invocation('toFlux', { receiver: ITEMS, after: [FLAT_MAP] }),
      { ...flatMap, receiver: `${ITEMS}.toFlux()` },
      request,
    ];

    expect(messages({ invocations })).toEqual([operator(ITEMS)]);
  });

  it.each([
    ['a lambda count that does not match the calls', { scopes: [] }],
    ['an operator argument that is no reference', { argument: 'mapper' }],
    ['a reference nothing records', { argument: '::relay' }],
  ])(
    'finds no worker for %s',
    (_, { scopes = [], argument }: { scopes?: Loose[]; argument?: string }) => {
      const passed = argument === undefined ? flatMap['arguments'] : [{ text: argument }];
      const invocations = [from, { ...flatMap, arguments: passed }, request];

      expect(messages({ invocations, scopes })).toEqual([]);
    },
  );

  it.each([
    ['to a helper on another object', 'other'],
    ['to a helper that reaches no request', undefined],
  ])('finds no work behind a reference %s', (_, receiver) => {
    const reference = invocation('relay', { reference: true, receiver });
    const passed = { ...flatMap, arguments: [{ text: '::relay' }] };
    const shape = {
      invocations: [from, passed, reference],
      functions: [fn('relay', { line: 7, owner: '' })],
      scopes: [{ id: 7, k: 'fun', name: 'relay', line: 7 }],
    };

    expect(messages(shape)).toEqual([]);
    expect(messages({ ...shape, scopes: [] })).toEqual([]);
  });

  it('names a flow without a receiver', () => {
    const merge = invocation('flatMapMerge', {
      arguments: [{ text: 'Int.MAX_VALUE' }],
    });
    const scopes = [{ ...worker, host: 'flatMapMerge' }];
    const lambda = { ...merge, arguments: [...[{ text: 'Int.MAX_VALUE' }], { text: '{ }' }] };

    expect(messages({ invocations: [lambda, request], scopes })).toEqual([
      reactiveFanOutMessage({
        form: 'flow',
        operator: 'flatMapMerge(Int.MAX_VALUE)',
        collection: 'the flow',
        work: { call: `${CLIENT}.${SEND}`, kind: 'remote' },
      }),
    ]);
  });
});

describe('reactive calls with parts missing', () => {
  it.each([
    [
      'an operator without a receiver',
      [from, invocation(FLAT_MAP, { arguments: [{ text: '{ }' }] })],
    ],
    [
      'a source that is no iterable',
      [
        invocation('load', { receiver: ITEMS, after: [FLAT_MAP] }),
        {
          ...flatMap,
          receiver: `${ITEMS}.load()`,
        },
      ],
    ],
    ['a source without a receiver', [invocation(FROM, { after: [FLAT_MAP] }), flatMap]],
  ])('allows %s', (_, invocations) => {
    expect(messages({ invocations: [...invocations, request] })).toEqual([]);
  });

  it('reports a subscription outside any function', () => {
    const scopes = [{ id: 1, k: 'class', name: 'Feed' }, worker];

    expect(identities({ invocations: [from, flatMap, request], scopes })).toEqual([
      `UnboundedReactiveFanOut:${hash(` ${ITEMS} ${FLAT_MAP} ${CLIENT}.${SEND}`)}`,
    ]);
  });
});
