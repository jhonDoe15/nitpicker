import { describe, expect, it } from 'vitest';
import { fieldOf, listOf } from '../../../../../../../../../shared/values/readers.mts';
import {
  file,
  fn,
  klass,
  parameter,
  type Loose,
} from '../../../test-support/spring-test-facts.mts';
import { springViews as typedSpringViews } from '../../../view/spring-view.mts';
import type { Read, SpringView } from '../../../typed/spring-shapes.mts';
import { bindingIndex } from '../bindings.mts';
import { requestFlow } from '../flow.mts';
import { judged, typed } from '../sinks.mts';

const CLIENT = 'org.springframework.web.client.RestClient';

function isSpringView(value: unknown): value is SpringView {
  return fieldOf(value, 'memo') !== undefined && fieldOf(value, 'chain') !== undefined;
}

function viewOf(overrides: Loose): SpringView {
  const facts = file({ scopes: [], invocations: [], locals: [], returnValues: [], ...overrides });
  const found: unknown = Reflect.apply(typedSpringViews, undefined, [
    { files: [facts], projectFiles: [facts], projectRoot: '/nonexistent' },
  ]);
  const view = listOf(found).find(isSpringView);
  if (view === undefined) {
    throw new Error('expected a view');
  }
  return view;
}

const API = { id: 1, k: 'class', qualified: 'Api', line: 1 };
const HANDLE = { id: 2, k: 'fun', name: 'handle', line: 3, parent: 1 };

const reading = (name: string, member?: string): Read[] => [{ name, member }];
const lambda = (id: number, overrides: Loose = {}): Loose => ({
  id,
  k: 'lambda',
  line: 5,
  parent: 2,
  reads: reading('urls'),
  ...overrides,
});
const local = (name: string, reads: Read[], overrides: Loose = {}): Loose => ({
  name,
  scope: 2,
  line: 10,
  reads,
  ...overrides,
});
const call = (name: string, overrides: Loose = {}): Loose => ({
  name,
  scope: 2,
  line: 12,
  arguments: [],
  ...overrides,
});
const from = (name: string): Loose => ({ text: name, reads: reading(name) });

type World = {
  scopes?: Loose[];
  locals?: Loose[];
  invocations?: Loose[];
  functions?: Loose[];
  properties?: Loose[];
  classes?: Loose[];
};

function world({
  scopes = [],
  locals = [],
  invocations = [],
  functions = [],
  properties = [],
  classes = [klass('Api'), klass('Request')],
}: World): SpringView {
  return viewOf({
    classes,
    functions: [
      fn('handle', {
        owner: 'Api',
        line: 3,
        parameters: [
          parameter('urls', 'List<String>'),
          parameter('shaped', 'List<Request>'),
          parameter('request', 'Request'),
        ],
      }),
      ...functions,
    ],
    properties,
    scopes: [API, HANDLE, ...scopes],
    locals,
    invocations,
  });
}

function tainted(view: SpringView, name: string, scope = 2): boolean {
  return requestFlow(view).tainted(reading(name), scope, { line: 100 });
}

describe('request values that pass into scopes', () => {
  it.each([
    { title: 'a mapping lambda', overrides: { host: 'map' }, name: 'it', expected: true },
    { title: 'an indexed lambda without names', overrides: { host: 'mapIndexed' }, name: 'it' },
    { title: 'a lambda that nothing hosts', overrides: {}, name: 'it' },
    { title: 'a lambda that records no reads', overrides: { host: 'let', reads: undefined } },
    { title: 'a loop', overrides: { k: 'loop' }, name: 'row' },
    {
      title: 'a loop over a parameter',
      overrides: { k: 'foreach', params: [{ name: 'row' }] },
      name: 'row',
      expected: true,
    },
    {
      title: 'a scope function on a receiver',
      overrides: { host: 'apply', qualifier: 'urls' },
      name: 'this',
      expected: true,
    },
  ])('follows $title', ({ overrides, name = 'it', expected = false }) => {
    expect(tainted(world({ scopes: [lambda(3, overrides)] }), name, 3)).toBe(expected);
  });

  it('keeps the element type of a shaped collection', () => {
    const view = world({
      scopes: [
        lambda(3, { host: 'map', reads: reading('shaped') }),
        lambda(4, { host: 'map', reads: reading('request') }),
      ],
    });
    const read = (scope: number): boolean =>
      requestFlow(view).tainted([{ name: 'it', member: 'url' }], scope, { line: 100 });

    expect([read(3), read(4)]).toEqual([true, false]);
  });
});

describe('request values that assignments carry', () => {
  const field = { name: 'field', owner: 'Api', line: 2, var: true, delegated: false };
  const assigned = (name: string, overrides: Loose): SpringView =>
    world({
      properties: [field],
      locals: [local('items', [], { line: 4 })],
      invocations: [call(name, { assign: true, ...overrides })],
    });

  it.each([
    { name: 'field', receiver: 'this', read: 'field', expected: true },
    { name: 'other', receiver: 'this', read: 'field', expected: false },
    { name: 'field', receiver: 'holder', read: 'field', expected: false },
    { name: 'plusAssign', receiver: 'items', read: 'items', expected: true },
  ])('follows $name on $receiver', ({ name, receiver, read, expected }) => {
    const view = assigned(name, { receiver, arguments: [from('urls')] });

    expect(tainted(view, read)).toBe(expected);
  });

  it('takes nothing from an assignment without arguments', () => {
    expect(tainted(assigned('items', {}), 'items')).toBe(false);
  });
});

describe('names that a read resolves', () => {
  const view = world({
    scopes: [
      lambda(3, { host: 'apply', qualifier: 'builder' }),
      { id: 5, k: 'fun', name: 'top', line: 20 },
    ],
    properties: [{ name: 'field', owner: 'Api', line: 2, var: true, delegated: false }],
    locals: [local('same', [], { line: 100 })],
  });
  const resolve = (read: Read, scope: number, holder?: unknown): unknown => {
    const index = bindingIndex(view);
    const place = holder === undefined ? { line: 100 } : { line: 100, holder: undefined };
    return index.resolve(read, scope, place);
  };

  it.each([
    { title: 'a member of the receiver', read: { name: 'url' }, scope: 3, node: '3:this' },
    { title: 'a property read through this', read: { name: 'this', member: 'field' }, scope: 2 },
    { title: 'a local of the same line', read: { name: 'same' }, scope: 2 },
  ])('finds $title', ({ read, scope, node }) => {
    expect(fieldOf(resolve(read, scope), 'node')).toBe(
      node ?? (read.name === 'same' ? '2:same@100' : '1:field'),
    );
  });

  it.each([
    { read: { name: 'this' }, scope: 2 },
    { read: { name: 'this', member: 'missing' }, scope: 2 },
    { read: { name: 'this', member: 'field' }, scope: 5 },
    { read: { name: 'unknown' }, scope: 5 },
  ])('finds nothing for $read.name in scope $scope', ({ read, scope }) => {
    expect(resolve(read, scope)).toBeUndefined();
  });

  it('reads a file that records no locals', () => {
    expect(bindingIndex(viewOf({ scopes: [API], locals: undefined })).names.size).toBe(1);
  });
});

describe('request values that a private helper receives', () => {
  const helper = (name: string, overrides: Loose = {}): Loose =>
    fn(name, {
      owner: 'Api',
      line: 30,
      visibility: 'private',
      parameters: [parameter('value', 'String')],
      ...overrides,
    });
  const scope = (name: string): Loose => ({ id: 7, k: 'fun', name, line: 30, parent: 1 });
  const passed = (
    overrides: Loose,
    invocation: Loose = {},
    others: { functions?: Loose[]; scopes?: Loose[] } = {},
  ): boolean =>
    tainted(
      world({
        functions: [helper('load', overrides), ...(others.functions ?? [])],
        scopes: [scope('load'), ...(others.scopes ?? [])],
        invocations: [call('load', { arguments: [from('urls')], ...invocation })],
      }),
      'value',
      7,
    );

  it.each([
    { title: 'a call of the class', overrides: {}, invocation: {}, expected: true },
    { title: 'a reference', overrides: {}, invocation: { reference: true } },
    {
      title: 'a local helper of the class',
      overrides: { local: true },
      invocation: {},
      expected: true,
    },
    {
      title: 'a companion helper named by its class',
      overrides: { owner: 'Api.Companion' },
      invocation: { receiver: 'Api' },
      expected: true,
    },
    {
      title: 'a companion helper on another receiver',
      overrides: { owner: 'Api.Companion' },
      invocation: { receiver: 'Other' },
    },
    { title: 'an extension without a receiver', overrides: { receiver: 'String' }, invocation: {} },
    {
      title: 'a top-level extension',
      overrides: { receiver: 'String', owner: '' },
      invocation: { receiver: 'name' },
      expected: true,
    },
  ])('follows $title', ({ overrides, invocation, expected = false }) => {
    expect(passed(overrides, invocation)).toBe(expected);
  });

  it.each([
    { type: 'CharSequence', literal: '"a"', expected: true },
    { type: 'Any', literal: '1', expected: true },
    { type: 'CharSequence', literal: '1', expected: false },
    { type: 'CharSequence', literal: 'build()', expected: true },
  ])('picks the overload of $type for $literal', ({ type, literal, expected }) => {
    const overloads = {
      functions: [
        helper('load', { line: 40, parameters: [parameter('a', 'Boolean'), parameter('b')] }),
        helper('load', { line: 50, parameters: [parameter('a', 'Double'), parameter('b')] }),
      ],
    };
    const two = [parameter('a', type), parameter('value', 'List<String>')];
    const given = { arguments: [{ text: literal }, from('urls')] };
    const others = {
      ...overloads,
      scopes: [40, 50].map((line) => ({ id: line, k: 'fun', name: 'load', line, parent: 1 })),
    };

    expect(passed({ parameters: two }, given, others)).toBe(expected);
  });

  it('passes the receiver of an extension on as this', () => {
    const view = world({
      functions: [helper('load', { receiver: 'String', owner: '', parameters: [] })],
      scopes: [scope('load')],
      invocations: [
        call('load', { receiver: 'urls', receiverReads: reading('urls') }),
        call('gone', { receiver: 'urls' }),
      ],
    });

    expect(tainted(view, 'this', 7)).toBe(true);
  });

  it('follows no helper that has no scope', () => {
    expect(passed({ line: 99 })).toBe(false);
  });
});

describe('request values that parameters seed', () => {
  const seeded = (type: string | undefined, overrides: Loose = {}): boolean =>
    tainted(
      world({
        functions: [
          fn('open', { owner: 'Api', line: 60, parameters: [parameter('p', type)], ...overrides }),
        ],
        scopes: [{ id: 8, k: 'fun', name: 'open', line: 60, parent: 1 }],
      }),
      'p',
      8,
    );

  it.each([
    { title: 'a text', type: 'String', expected: true },
    {
      title: 'a text on an extension',
      type: 'String',
      overrides: { receiver: 'Request' },
      expected: true,
    },
    { title: 'a function type', type: '() -> Unit' },
    { title: 'no type', type: undefined },
    { title: 'a private function', type: 'String', overrides: { visibility: 'private' } },
    {
      title: 'an injected value',
      type: 'String',
      overrides: {
        parameters: [
          parameter('p', 'String', {
            annotationEntries: [
              { name: 'Value', type: 'org.springframework.beans.factory.annotation.Value' },
            ],
          }),
        ],
      },
    },
  ])('takes $title', ({ type, overrides = {}, expected = false }) => {
    expect(seeded(type, overrides)).toBe(expected);
  });

  it('seeds no constructor of a component and no scope without a class', () => {
    const view = world({
      classes: [
        klass('Api', {
          annotations: [{ name: 'Component', type: 'org.springframework.stereotype.Component' }],
        }),
      ],
      functions: [
        fn('<init>', { owner: 'Api', line: 70, parameters: [parameter('url', 'String')] }),
      ],
      scopes: [
        { id: 9, k: 'fun', name: '<init>', line: 70, parent: 1 },
        { id: 10, k: 'class', line: 80 },
      ],
    });

    expect(tainted(view, 'url', 9)).toBe(false);
  });
});

describe('the sinks that a scope judges', () => {
  const annotation = (name: string, qualified: string): Loose => ({
    name,
    type: qualified,
    arguments: [],
  });
  const configured = klass('Config', {
    annotations: [
      annotation('Configuration', 'org.springframework.context.annotation.Configuration'),
    ],
  });
  const component = klass('Api', {
    annotations: [annotation('Component', 'org.springframework.stereotype.Component')],
  });
  const view = world({
    classes: [component, configured],
    functions: [
      fn('bean', {
        owner: 'Api',
        line: 90,
        annotationEntries: [annotation('Bean', 'org.springframework.context.annotation.Bean')],
      }),
    ],
    scopes: [
      { id: 11, k: 'fun', name: 'bean', line: 90, parent: 1 },
      { id: 12, k: 'fun', name: '<init>', line: 91, parent: 1 },
      { id: 13, k: 'class', qualified: 'Config', line: 92 },
      { id: 14, k: 'fun', name: 'gone', line: 93, parent: 1 },
    ],
  });

  it.each([
    { scope: 2, expected: true },
    { scope: 14, expected: true },
    { scope: 11, expected: false },
    { scope: 12, expected: false },
    { scope: 13, expected: false },
    { scope: 1, expected: false },
    { scope: undefined, expected: true },
  ])('judges scope $scope', ({ scope, expected }) => {
    expect(judged(view, scope)).toBe(expected);
  });

  it.each([
    { origin: { root: CLIENT, call: 'create' }, type: CLIENT, expected: true },
    { origin: { root: CLIENT, call: 'builder' }, type: `${CLIENT}.Builder`, expected: true },
    { origin: { root: CLIENT, call: 'mutate' }, type: CLIENT, expected: false },
    { origin: { root: CLIENT }, type: CLIENT, expected: false },
    { origin: { root: 'Other', call: 'create' }, type: CLIENT, expected: false },
  ])('types a client from $origin.call of $origin.root', ({ origin, type, expected }) => {
    const client = world({ locals: [local('client', [], { line: 4, origin })] });
    const invocation = { name: 'get', scope: 2, line: 12, arguments: [], receiver: 'client' };

    expect(typed(client, invocation, new Set([type]))).toBe(expected);
  });

  it('types nothing without a receiver', () => {
    const invocation = { name: 'get', scope: 2, line: 12, arguments: [] };

    expect(typed(view, invocation, new Set([CLIENT]))).toBe(false);
  });
});

describe('facts that record no type, locals or returned values', () => {
  it('follows nothing without locals and returned values', () => {
    const view = viewOf({ classes: [], functions: [], properties: [], locals: undefined });
    const empty = viewOf({ classes: [], functions: [], properties: [], returnValues: undefined });

    expect([tainted(view, 'urls'), tainted(empty, 'urls')]).toEqual([false, false]);
  });

  it('keeps the shape of a value that is renamed and skips an untyped parameter', () => {
    const view = world({
      functions: [
        fn('plain', {
          owner: 'Api',
          line: 30,
          parameters: [parameter('raw', 'Int', { type: undefined })],
        }),
      ],
      scopes: [{ id: 6, k: 'fun', name: 'plain', line: 30, parent: 1 }],
      locals: [local('copy', reading('request'), { line: 4 })],
    });

    expect([
      requestFlow(view).tainted([{ name: 'copy', member: 'url' }], 2, { line: 100 }),
      tainted(view, 'raw', 6),
    ]).toEqual([true, false]);
  });

  it('takes no assignment to a member of another object', () => {
    const view = world({
      scopes: [lambda(3, { host: 'apply', qualifier: 'request' })],
      invocations: [
        call('target', { scope: 3, receiver: 'this', assign: true, arguments: [from('urls')] }),
      ],
    });

    expect(tainted(view, 'target', 3)).toBe(false);
  });
});
