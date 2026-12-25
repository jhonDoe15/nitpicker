import { describe, expect, it } from 'vitest';
import {
  file,
  fn,
  importOf,
  property,
  type Loose,
} from '../../../spring/test-support/spring-test-facts.mts';
import { fanOutFindings, fanOutMessage } from '../fan-out.mts';
import { fixtureProject } from '../test-support/fan-out-support.mts';
import { isFixed } from '../sites.mts';
import { ruleViews } from '../../../spring/view/spring-view.mts';
import type { SourceFile } from '../../../spring/typed/spring-shapes.mts';

const HTTP = 'java.net.http.HttpClient';
const CLIENT = 'client';
const SEND = 'send';
const ASYNC = 'async';
const URLS = 'urls';
const LAMBDA = 'lambda';

function isSource(value: unknown): value is SourceFile {
  return typeof value === 'object' && value !== null && 'file' in value;
}

function lambda(id: number, parent: number, overrides: Loose): Loose {
  return { id, k: LAMBDA, parent, line: id, ...overrides };
}

function mapSite(overrides: Loose = {}): Loose {
  return lambda(2, 1, {
    host: 'map',
    qualifier: URLS,
    collection: { root: URLS, links: [] },
    ...overrides,
  });
}

const TASK = lambda(3, 2, { host: ASYNC });

function send(overrides: Loose = {}): Loose {
  return { name: SEND, receiver: CLIENT, scope: 3, line: 3, arguments: [], ...overrides };
}

type Shape = {
  site?: Loose;
  scopes?: Loose[];
  invocations?: Loose[];
  locals?: Loose[];
  globals?: Loose[] | undefined;
  functions?: Loose[];
  properties?: Loose[];
  imports?: Loose[];
  outer?: Loose;
};

function source({
  site = mapSite(),
  scopes = [TASK],
  invocations = [send()],
  locals = [],
  globals,
  functions = [],
  properties = [],
  imports = [],
  outer,
}: Shape): SourceFile {
  const found: unknown = file({
    file: 'Fan.kt',
    imports: [importOf(HTTP), ...imports],
    classes: [],
    functions,
    properties,
    scopes: [
      ...(outer === undefined ? [] : [outer]),
      { id: 1, k: 'fun', name: 'load', parent: outer?.['id'], line: 1 },
      site,
      ...scopes,
    ],
    invocations,
    locals: [{ name: CLIENT, scope: 1, line: 1, type: 'HttpClient' }, ...locals],
    globals,
  });
  if (!isSource(found)) {
    throw new TypeError('no facts');
  }
  return found;
}

function findings(shape: Shape, others: SourceFile[] = []): string[] {
  const own = source(shape);
  return fanOutFindings({
    own: [own],
    projectFiles: [own, ...others],
    projectRoot: '/nonexistent',
    javaRoots: [],
  }).findings.map(({ message }) => message);
}

function reported(collection: string, call = `${CLIENT}.${SEND}`, helper?: string): string {
  return fanOutMessage({ starter: ASYNC, collection, work: { call, helper, kind: 'remote' } });
}

function ranged(from: string, to: string, range = `${from}..${to}`): Loose {
  return mapSite({
    qualifier: undefined,
    range,
    collection: { root: 'range', links: [], range: { from, to } },
  });
}

describe('fan-out over collections of a known or unknown size', () => {
  it.each([
    ['a plain list', {}, URLS],
    ['a range up to a size', { site: ranged('0', 'urls.size') }, URLS],
    ['the indices of a list', { site: mapSite({ qualifier: 'urls.indices' }) }, URLS],
    [
      'a repeat over a size',
      { site: lambda(2, 1, { host: 'repeat', argument: 'urls.size' }) },
      URLS,
    ],
    [
      'a label longer than the limit',
      { site: mapSite({ qualifier: `urls.filter { it.startsWith("https://") }.map { it }` }) },
      URLS,
    ],
    [
      'a long label without a root',
      {
        site: mapSite({
          qualifier: `repository.findEverythingThatWasEverStoredSoFar(limit)`,
          collection: { links: [] },
        }),
      },
      'the collection',
    ],
    ['a site without any text', { site: mapSite({ qualifier: undefined }) }, ''],
  ])('reports %s', (_, shape, collection) => {
    expect(findings(shape)).toEqual([reported(collection)]);
  });

  it.each([
    ['a repeat over a number', { site: lambda(2, 1, { host: 'repeat', argument: '3' }) }],
    ['a repeat without a count', { site: lambda(2, 1, { host: 'repeat' }) }],
    [
      'a repeat over a local that aliases no size',
      {
        site: lambda(2, 1, { host: 'repeat', argument: 'total' }),
        locals: [{ name: 'total', scope: 1, line: 1 }],
      },
    ],
    ['a range between numbers', { site: ranged('0', '3') }],
    [
      'a list built in the function',
      { locals: [{ name: URLS, scope: 1, line: 1, initializer: 'listOf' }] },
    ],
    [
      'an enum listed with a type argument',
      { site: mapSite({ collection: { links: [{ name: 'enumValues' }] } }) },
    ],
    [
      'a builder call with arguments',
      { site: mapSite({ collection: { links: [{ name: 'listOf', arguments: ['a'] }] } }) },
    ],
  ])('allows %s', (_, shape) => {
    expect(findings(shape)).toEqual([]);
  });

  it('reads a repeat count through a local that aliases a size', () => {
    const site = lambda(2, 1, { host: 'repeat', argument: 'total' });
    const locals = [{ name: 'total', scope: 1, line: 1, alias: 'urls.size' }];

    expect(findings({ site, locals })).toEqual([reported('total')]);
  });

  it('does not treat a var property, or a name nothing declares, as a fixed collection', () => {
    const outer = { id: 9, k: 'class', name: 'Crawler', qualified: 'Crawler', line: 1 };
    const properties = [property(URLS, 'Crawler', { var: true, initializer: 'listOf' })];

    expect(findings({ outer, properties })).toEqual([reported(URLS)]);
  });
});

describe('fan-out starters and sites', () => {
  it.each([
    ['a future on a cached pool', 'supplyAsync', [{ text: 'pool' }]],
    ['a future on the common pool', 'runAsync', []],
  ])('reports %s', (_, host, passed) => {
    const scopes = [lambda(3, 2, { host })];
    const start = { name: host, scope: 2, line: 3, arguments: passed };
    const locals = [{ name: 'pool', scope: 1, line: 1, type: 'newCachedThreadPool' }];

    expect(findings({ scopes, invocations: [send(), start], locals })).toHaveLength(1);
  });

  it('allows a future on a pool of unknown kind and a submit without a pool', () => {
    const start = { name: 'supplyAsync', scope: 2, line: 3, arguments: [{ text: 'bounded' }] };
    const future = [lambda(3, 2, { host: 'supplyAsync' })];
    const submit = [lambda(3, 2, { host: 'submit' })];

    expect(findings({ scopes: future, invocations: [send(), start] })).toEqual([]);
    expect(findings({ scopes: submit })).toEqual([]);
  });

  it('reports one finding for two tasks of one element and none for a task outside a loop', () => {
    const second = lambda(4, 2, { host: ASYNC });
    const calls = [send(), send({ scope: 4, line: 4 })];

    expect(findings({ scopes: [TASK, second], invocations: calls })).toEqual([reported(URLS)]);
    expect(findings({ scopes: [lambda(3, 1, { host: ASYNC })] })).toEqual([]);
  });

  it('numbers a second identical site and names no function for one outside every function', () => {
    const outer = mapSite({ parent: undefined, id: 4, line: 4 });
    const scopes = [TASK, outer, lambda(5, 4, { host: ASYNC })];
    const site = mapSite({ parent: undefined });
    const locals = [2, 4].map((scope) => ({ name: CLIENT, scope, line: 1, type: 'HttpClient' }));
    const invocations = [send(), send({ scope: 5, line: 5 })];
    const own = source({ site, scopes, invocations, locals });

    const identities = fanOutFindings({
      own: [own],
      projectFiles: [own],
      projectRoot: '/nonexistent',
      javaRoots: [],
    }).findings.map(({ identity }) => identity);

    expect(identities[1]).toBe(`${String(identities[0])}#2`);
  });
});

describe('work a task reaches', () => {
  const helper = fn('relay', { line: 7, owner: '' });
  const relayScope = { id: 7, k: 'fun', name: 'relay', line: 7 };
  const relayed = send({ scope: 7, line: 8 });
  const call = { name: 'relay', scope: 3, line: 3, arguments: [] };

  it('follows a helper once even when it calls itself', () => {
    const again = { ...call, scope: 7, line: 9 };
    const shape = {
      scopes: [TASK, relayScope],
      functions: [helper],
      invocations: [call, relayed, again],
      locals: [{ name: CLIENT, scope: 7, line: 7, type: 'HttpClient' }],
    };

    expect(findings(shape)).toEqual([reported(URLS, `${CLIENT}.${SEND}`, 'relay')]);
  });

  it('finds nothing behind a helper without a scope or a call that is not a request', () => {
    expect(findings({ functions: [helper], invocations: [call] })).toEqual([]);
    expect(findings({ invocations: [send({ name: 'close' })] })).toEqual([]);
    expect(findings({ invocations: [{ ...call, receiver: 'unknown' }] })).toEqual([]);
  });

  it.each([
    ['semaphore', undefined, []],
    ['lock', undefined, [`urls`]],
    ['lock', 'Semaphore', []],
  ])('reads an acquire on %s typed %s', (receiver, type, expected) => {
    const acquire = { name: 'acquire', receiver, scope: 3, line: 2, arguments: [] };
    const locals = [{ name: receiver, scope: 1, line: 1, type }];
    const imports = [importOf('kotlinx.coroutines.sync.Semaphore')];

    expect(findings({ invocations: [acquire, send()], locals, imports })).toEqual(
      expected.map((collection) => reported(collection)),
    );
  });

  it('reads an acquire without a receiver as unguarded', () => {
    const acquire = { name: 'acquire', scope: 3, line: 2, arguments: [] };

    expect(findings({ invocations: [acquire, send()] })).toEqual([reported(URLS)]);
  });

  it.each([
    ['imported by name', 'shared.api', [importOf('shared.api')], 1],
    ['imported by a star', 'shared', [importOf('shared', { all: true })], 1],
    ['not imported', 'shared', [], 0],
  ])('reads a top-level client %s', (_, packageName, imports, count) => {
    const other: unknown = file({
      file: 'Shared.kt',
      package: packageName,
      imports: [importOf(HTTP)],
      scopes: [],
      invocations: [],
      functions: [],
      globals: [{ name: 'api', line: 1, initializer: 'HttpClient' }],
    });
    const given = packageName === 'shared.api' ? [importOf('shared.api.api')] : imports;
    const others = isSource(other) ? [other] : [];

    const found = findings({ invocations: [send({ receiver: 'api' })], imports: given }, others);

    expect(found).toHaveLength(count);
  });
});

describe('the recorded fixture project', () => {
  it('refuses to read a source outside itself', () => {
    const { lineOf } = fixtureProject('kotlin-fan-out-project', 'kotlin-fan-out', /fun (\w+)/u);

    expect(() => lineOf('../outside.kt', 'fun')).toThrow(
      '../outside.kt is outside the fixture project',
    );
  });
});

describe('fan-out on facts without recorded locals', () => {
  it('reads a name with no local declaration as of unknown size', () => {
    const facts = source({});
    const views = ruleViews([{ ...facts, locals: undefined }], [facts]);

    expect(
      views.map((view) => [
        isFixed(view, { parent: 1, host: 'repeat', argument: 'count' }),
        isFixed(view, { parent: 1, collection: { root: URLS, links: [] } }),
      ]),
    ).toEqual([[true, false]]);
  });
});

describe('fan-out on calls a client does not send with', () => {
  it('ignores a method that sends nothing', () => {
    expect(findings({ invocations: [send({ name: 'version' })] })).toEqual([]);
    expect(findings({ invocations: [send()] })).toEqual([reported(URLS)]);
  });
});
