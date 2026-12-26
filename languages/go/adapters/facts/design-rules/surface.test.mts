import { describe, expect, it } from 'vitest';
import { designRows } from './test-support/support.mts';
import { fn, owner } from '../../../../../shared/rules/design/test-support/design-facts.mts';
import type { DesignCallable } from '../../go-types.mts';

type Fields = { readonly [field: string]: unknown };

const store = owner('store/store.go', 'Store', {
  fields: [{ name: 'readings' }, { name: 'writes' }],
});
const sync = fn(owner('store/disk.go'), 'Sync');
const works = { calls: [{ target: sync.id, line: 2, receiver: 's' }] };
const members = {
  readA: fn(store, 'ReadA', { ownFields: ['readings'], ...works }),
  readB: fn(store, 'ReadB', { ownFields: ['readings'], ...works }),
  writeX: fn(store, 'WriteX', { ownFields: ['writes'], ...works }),
  writeY: fn(store, 'WriteY', { ownFields: ['writes'], ...works }),
};

function user(file: string, name: string, used: readonly DesignCallable[]) {
  return fn(owner(file), name, {
    calls: used.map(({ id }, line) => ({ target: id, line: line + 3, receiver: 's' })),
  });
}

function split(extra: Readonly<Record<string, Fields>> = {}) {
  const reports = user('reports/report.go', 'Render', [members.readA, members.readB]);
  const imports = user('imports/load.go', 'Load', [members.writeX, members.writeY]);
  const callables = [...Object.values(members), sync, reports, imports];
  return {
    types: [
      store,
      ...['store/disk.go', 'reports/report.go', 'imports/load.go'].map((file) => owner(file)),
    ],
    callables: callables.map((callable) => ({ ...callable, ...extra[callable.name] })),
  };
}

describe('disjoint-consumer-groups on Go facts', () => {
  it('reports a struct whose methods split into two groups no caller file uses together', () => {
    const rows = designRows(split(), 'disjoint-consumer-groups', { module: 'shop' });
    expect(rows).toEqual([
      {
        path: 'store/store.go',
        identity: 'store/store.go#Store',
        classification: 'descriptive',
        line: 1,
      },
    ]);
  });

  it.each([
    ['one field shared by both groups', { WriteX: { ownFields: ['readings'] } }],
    [
      'a caller file that uses both groups',
      {
        Render: {
          calls: Object.values(members).map(({ id }, line) => ({ target: id, line: line + 3 })),
        },
      },
    ],
  ])('passes %s', (_, extra) => {
    expect(designRows(split(extra), 'disjoint-consumer-groups', { module: 'shop' })).toEqual([]);
  });

  it('passes a struct of a package other modules can import', () => {
    expect(designRows(split(), 'disjoint-consumer-groups')).toEqual([]);
  });

  it('counts a function value used from another file as a use', () => {
    const facts = split();
    const render = facts.callables.find(({ name }) => name === 'Render');
    const callables = facts.callables.map((callable) =>
      callable === render
        ? {
            ...render,
            calls: [],
            references: [members.readA.id, members.readB.id, members.writeX.id],
          }
        : callable,
    );
    expect(
      designRows({ ...facts, callables }, 'disjoint-consumer-groups', { module: 'shop' }),
    ).toEqual([]);
  });
});

const endpoint = [
  { name: 'host', type: 'string' },
  { name: 'port', type: 'int' },
  { name: 'secure', type: 'bool' },
];

function endpoints(files: readonly string[], params: readonly Fields[] = endpoint) {
  const modules = files.map((file) => owner(file));
  const sites = modules.map((module, line) => fn(module, `F${String(line)}`, { params }));
  return { types: modules, callables: sites };
}

describe('data-clump on Go facts', () => {
  const files = ['net/connect.go', 'web/serve.go', 'cli/dial.go'];

  it('reports the same typed parameters in three exported functions of three files', () => {
    expect(designRows(endpoints(files), 'data-clump', { module: 'shop' })).toEqual([
      {
        path: 'cli/dial.go',
        identity: 'host: string, port: int, secure: bool',
        classification: 'descriptive',
        line: 2,
      },
    ]);
  });

  it.each([
    ['two functions', files.slice(0, 2), endpoint],
    ['float64 coordinates', files, ['x', 'y', 'z'].map((name) => ({ name, type: 'float64' }))],
    ['blank parameters', files, endpoint.map((param) => ({ ...param, name: '_' }))],
  ])('passes %s', (_, sites, params) => {
    expect(designRows(endpoints(sites, params), 'data-clump', { module: 'shop' })).toEqual([]);
  });

  it('passes functions of a package other modules can import', () => {
    expect(designRows(endpoints(files), 'data-clump')).toEqual([]);
  });
});
