import { describe, expect, it } from 'vitest';
import {
  file,
  fn,
  klass,
  parameter,
  property,
  type Loose,
} from '../../../test-support/loose-facts.mts';
import { springViews } from '../../test-support/spring-test-facts.mts';

const LAMBDA = 'lambda';
const PARTITION = 'partition';
const PAIRS = 'List<Pair<String,Int>>';
const NAMES = 'List<String>';
const ANY_LIST = 'List<Any>';

type View = {
  typeOf: (scope: number, text: string) => unknown;
  declaresLocally: (scope: number, name: string) => boolean;
  receiverOf: (invocation: Loose) => unknown;
};

function lambda(id: number, overrides: Loose): Loose {
  return { id, k: LAMBDA, parent: 2, line: id, ...overrides };
}

function local(name: string, overrides: Loose = {}): Loose {
  return { name, scope: 2, line: 2, ...overrides };
}

function invocation(name: string, assignedTo: string, overrides: Loose = {}): Loose {
  return { name, assignedTo, scope: 2, line: 2, arguments: [], ...overrides };
}

const SOURCE = file({
  file: 'Sample.kt',
  imports: [],
  classes: [
    klass('Box', {
      primaryParameters: [parameter('label', 'String', { property: 'val' })],
      annotations: [],
    }),
    klass('Tag', { primaryParameters: [parameter('words', NAMES, { property: 'val' })] }),
  ],
  functions: [
    fn('load', { owner: 'Box', line: 2, parameters: [parameter('pairs', PAIRS)] }),
    fn('helper', { owner: '', line: 30, returnType: 'Long' }),
    fn('names', { owner: '', line: 31, receiver: 'Box' }),
  ],
  properties: [property('count', 'Box', { type: undefined, initializer: 'Int' })],
  scopes: [
    { id: 1, k: 'class', qualified: 'Box', name: 'Box', line: 1 },
    { id: 2, k: 'fun', name: 'load', parent: 1, line: 2 },
    lambda(3, {
      host: 'forEachIndexed',
      qualifier: 'pairs',
      params: [{ name: 'i' }, { name: 'p' }],
    }),
    lambda(4, { host: 'forEach', qualifier: 'pairs', params: [{ name: 'a' }, { name: 'b' }] }),
    lambda(5, { host: 'let', qualifier: 'pairs', params: undefined }),
    lambda(6, { host: 'forEach', qualifier: undefined, params: [{ name: 'x' }] }),
    lambda(7, { host: 'forEach', qualifier: 'pairs', params: [{ name: 'c', component: 2 }] }),
    { id: 8, k: 'fun', name: 'names', line: 31 },
    { id: 9, k: 'class', line: 40 },
    { id: 10, k: 'for', parent: 2, line: 10, range: 'pairs' },
    lambda(11, { host: 'let' }),
    lambda(12, { host: 'with', argument: 'pairs' }),
    lambda(13, { host: 'run', qualifier: 'pairs' }),
    lambda(14, { host: 'apply', qualifier: 'this' }),
    lambda(15, { host: 'forEach', qualifier: 'pairs', params: undefined }),
    lambda(16, { host: 'map', params: [{ name: 'n', type: 'Short' }] }),
    lambda(17, { host: 'with', argument: 'pairs', parent: undefined }),
    { id: 18, k: 'for', parent: 2, line: 18, range: 'pairs', params: [{ name: 'f' }] },
  ],
  locals: [
    local('left', { component: 1, initializer: PARTITION }),
    local('typed', { component: 1, type: 'Short' }),
    local('unknownPart', { component: 1 }),
    local('grouped', { initializer: 'groupBy' }),
    local('built', { initializer: 'Widget' }),
    local('copy', { alias: 'pairs' }),
    local('nothing'),
    local('later', { initializer: 'listOf', initializerTypeArguments: '<Int>' }),
    local('called', {}),
    local('grouping', { initializer: 'groupBy' }),
  ],
  invocations: [
    invocation('listOf', 'later', { line: 3 }),
    invocation('unknown', 'called'),
    invocation('unknown', 'grouping'),
  ],
});

function view(source: Loose = SOURCE): View {
  const [found] = springViews({
    files: [source],
    projectFiles: [source],
    projectRoot: '/nonexistent',
    javaRoots: [],
  });
  const value: unknown = found;
  if (!isView(value)) {
    throw new TypeError('no view');
  }
  return value;
}

function isView(value: unknown): value is View {
  return typeof value === 'object' && value !== null && 'declaresLocally' in value;
}

describe('types of lambda parameters', () => {
  it.each([
    ['the index of an indexed host', 3, 'i', 'Int'],
    ['the element of an indexed host', 3, 'p', 'Pair<String,Int>'],
    ['the first of two parameters as a component', 4, 'a', 'String'],
    ['the second of two parameters as a component', 4, 'b', 'Int'],
    ['the implicit it of let', 5, 'it', PAIRS],
    ['a parameter of a lambda without a subject', 6, 'x', undefined],
    ['a destructured component', 7, 'c', 'Int'],
    ['a name the lambda does not declare', 7, 'pairs', PAIRS],
    ['the implicit it of an iteration', 15, 'it', 'Pair<String,Int>'],
    ['a typed lambda parameter', 16, 'n', 'Short'],
    ['a loop parameter', 18, 'f', 'Pair<String,Int>'],
    ['this inside with', 12, 'this', PAIRS],
    ['this inside an extension function', 8, 'this', 'Box'],
  ])('types %s', (_, scope, text, type) => {
    expect(view().typeOf(scope, text)).toBe(type);
  });
});

describe('types of locals and members', () => {
  it.each([
    ['a partition half', 'left', ANY_LIST],
    ['a typed component', 'typed', 'Short'],
    ['a component with no initializer', 'unknownPart', undefined],
    ['a groupBy initializer', 'grouped', 'Map<Any, List<Any>>'],
    ['a constructor initializer', 'built', 'Widget'],
    ['an alias', 'copy', PAIRS],
    ['a local with no evidence', 'nothing', undefined],
    ['a factory call on a later line', 'later', 'List'],
    ['an unresolved call without an initializer', 'called', undefined],
    ['an unresolved call with a groupBy initializer', 'grouping', 'Map<Any, List<Any>>'],
    ['a constructor property', 'label', 'String'],
    ['a property typed by its initializer', 'count', 'Int'],
    ['a name nothing declares', 'missing', undefined],
    ['an empty expression', '', undefined],
    ['this outside any receiver', 'this', undefined],
    ['type arguments without a call', 'Foo<Int>', undefined],
    ['text that is no selector', 'a +', undefined],
    ['a member of an unknown value', 'missing.size', undefined],
    ['an expression nested past the depth limit', '((((((((((label))))))))))', undefined],
  ])('types %s', (_, text, type) => {
    expect(view().typeOf(2, text)).toBe(type);
  });

  it('reads no member type in a class scope without a name', () => {
    expect(view().typeOf(9, 'label')).toBeUndefined();
  });
});

describe('receivers and local declarations', () => {
  it('gives no receiver to a bare call inside an extension function', () => {
    expect(view().receiverOf({ name: 'trim', scope: 8 })).toBeUndefined();
  });

  it.each([
    ['it inside let', 5, 'it', { text: 'pairs', scope: 2 }],
    ['it outside a lambda', 2, 'it', { text: 'it', scope: 2 }],
    ['it inside a lambda without a subject', 11, 'it', { text: 'it', scope: 11 }],
    ['a bare call inside with', 12, undefined, { text: 'pairs', scope: 2 }],
    ['a bare call inside run', 13, undefined, { text: 'pairs', scope: 2 }],
    ['a bare call inside apply on this', 14, undefined, undefined],
    ['a bare call inside a plain lambda', 15, undefined, undefined],
    ['a bare call with no enclosing boundary', 17, undefined, { text: 'pairs', scope: undefined }],
    ['a bare call in a class body', 9, undefined, undefined],
    ['a named value', 2, 'pairs', { text: 'pairs', scope: 2 }],
  ])('reads the receiver of %s', (_, scope, receiver, expected) => {
    expect(view().receiverOf({ name: 'trim', scope, receiver })).toEqual(expected);
  });

  it.each([
    ['a function parameter', 4, 'pairs', true],
    ['a lambda parameter', 4, 'a', true],
    ['the implicit it', 5, 'it', true],
    ['a local', 4, 'left', true],
    ['a loop scope without parameters', 10, 'it', false],
    ['a member of the class', 4, 'label', false],
  ])('finds %s', (_, scope, name, declared) => {
    expect(view().declaresLocally(scope, name)).toBe(declared);
  });

  it('finds nothing in a file without locals', () => {
    const bare = view({ ...SOURCE, locals: undefined });

    expect(bare.declaresLocally(2, 'left')).toBe(false);
    expect(bare.typeOf(2, 'left')).toBeUndefined();
  });
});
