import { describe, expect, it } from 'vitest';
import {
  EVERYTHING,
  NAMED_EXPORTS,
  isCovered,
  moduleLinks,
  reexportGraph,
} from './reexport-graph.mts';
import type { GraphLink, ModuleExports, Reference } from './typed/graph-types.mts';

function named(
  exported: string,
  source: string,
  imported = exported,
  extra: { readonly namespace?: true; readonly viaImport?: true } = {},
): GraphLink {
  return { exported, imported, source, ...extra };
}

function graphOf(modules: Readonly<Record<string, readonly GraphLink[]>>) {
  return reexportGraph((file) => ({ edges: modules[file] ?? [], references: [] }));
}

function surface(
  modules: Readonly<Record<string, readonly GraphLink[]>>,
  entries: readonly string[],
) {
  const used = graphOf(modules).surfaceOf(entries);
  return (file: string, name: string) => isCovered(used, { file, name });
}

describe('the public surface of entries', () => {
  it('follows named, renamed and star re-exports through barrels', () => {
    const isPublic = surface(
      {
        '/index.ts': [named('shown', '/barrel.ts', 'inner'), { star: true, source: '/stars.ts' }],
        '/barrel.ts': [
          named('inner', '/deep.ts', 'original'),
          named('hidden', '/deep.ts', 'secret'),
        ],
        '/stars.ts': [named('leaf', '/leaf.ts')],
      },
      ['/index.ts'],
    );

    expect(isPublic('/deep.ts', 'original')).toBe(true);
    expect(isPublic('/deep.ts', 'secret')).toBe(false);
    expect(isPublic('/leaf.ts', 'leaf')).toBe(true);
  });

  it('does not let a star re-export carry the default export', () => {
    const isPublic = surface({ '/index.ts': [{ star: true, source: '/leaf.ts' }] }, ['/index.ts']);

    expect(isPublic('/leaf.ts', 'value')).toBe(true);
    expect(isPublic('/leaf.ts', 'default')).toBe(false);
  });

  it('takes everything a namespace re-export names', () => {
    const isPublic = surface({ '/index.ts': [named('all', '/leaf.ts', EVERYTHING)] }, [
      '/index.ts',
    ]);

    expect(isPublic('/leaf.ts', 'default')).toBe(true);
  });
});

describe('the declarations behind a re-export', () => {
  it('names no host export for an export * as, which knip never lists', () => {
    const graph = graphOf({
      '/entry.ts': [named('shelf', '/shelf.ts', EVERYTHING, { namespace: true })],
    });

    expect(graph.chainsOf('/entry.ts')).toEqual([
      {
        hostFile: '/entry.ts',
        hostName: undefined,
        node: { file: '/shelf.ts', name: EVERYTHING, viaImport: false },
      },
    ]);
  });

  it('follows barrels, renames and imports that are only exported again to the declaration', () => {
    const graph = graphOf({
      '/entry.ts': [named('final', '/one.ts', 'step')],
      '/one.ts': [named('step', '/two.ts', 'inner', { viaImport: true })],
      '/two.ts': [named('inner', '/impl.ts', 'original')],
    });

    expect(graph.chainsOf('/entry.ts')).toEqual([
      {
        hostFile: '/entry.ts',
        hostName: 'final',
        node: { file: '/impl.ts', name: 'original', viaImport: true },
      },
    ]);
  });

  it('stops on a cycle', () => {
    const graph = graphOf({
      '/a.ts': [named('x', '/b.ts')],
      '/b.ts': [named('x', '/a.ts')],
    });

    expect(graph.chainsOf('/a.ts')).toEqual([]);
  });

  it('keeps a star re-export as the names of its source', () => {
    const graph = graphOf({ '/entry.ts': [{ star: true, source: '/feature.ts' }] });

    expect(graph.chainsOf('/entry.ts')).toEqual([
      {
        hostFile: '/entry.ts',
        hostName: undefined,
        node: { file: '/feature.ts', name: NAMED_EXPORTS, viaImport: false },
      },
    ]);
  });
});

describe('the links of one module', () => {
  const NO_EXPORTS = { aliases: [], locals: [], namespaces: [], reexports: [] };
  const IMPORTS = [{ specifier: './api', named: [{ local: 'handle', imported: 'handle' }] }];

  function linksOf({
    exports = {},
    referenced = [],
    members = new Map(),
    imports = IMPORTS,
  }: {
    exports?: Partial<ModuleExports>;
    referenced?: readonly string[];
    members?: ReadonlyMap<string, readonly (string | undefined)[] | undefined>;
    imports?: Parameters<typeof moduleLinks>[0]['imports'];
  }) {
    return moduleLinks({
      imports,
      dynamicImports: [],
      exports: { ...NO_EXPORTS, ...exports },
      referenced: new Set(referenced),
      members,
    });
  }

  it('marks the edge of an export * as, which knip never lists as an export of its own', () => {
    const { edges } = linksOf({
      exports: { namespaces: [{ specifier: './shelf', name: 'shelf' }] },
    });

    expect(edges).toEqual([
      { exported: 'shelf', imported: EVERYTHING, namespace: true, specifier: './shelf' },
    ]);
  });

  it('turns a const that only aliases an import into an edge, not a reference', () => {
    const exports = { aliases: [{ local: 'handle', exported: 'serve' }] };

    expect(linksOf({ exports })).toEqual({
      edges: [{ exported: 'serve', imported: 'handle', specifier: './api', viaImport: true }],
      references: [],
    });
  });

  it('keeps the import a reference when the module reads the alias', () => {
    const exports = { aliases: [{ local: 'handle', exported: 'serve' }] };

    expect(linksOf({ exports, referenced: ['serve'] })).toEqual({
      edges: [],
      references: [{ specifier: './api', imported: 'handle' }],
    });
  });

  it('follows an alias that the file passes onward as further aliases of the same import', () => {
    const exports = {
      aliases: [
        { local: 'handle', exported: 'serve' },
        { local: 'serve', exported: 'wrapped' },
      ],
      locals: [
        { local: 'serve', exported: 'default' },
        { local: 'serve', exported: 'run' },
      ],
    };
    const edge = (exported: string) => ({
      exported,
      imported: 'handle',
      specifier: './api',
      viaImport: true,
    });

    expect(
      linksOf({ exports }).edges.toSorted((a, b) =>
        (a.exported ?? '').localeCompare(b.exported ?? ''),
      ),
    ).toEqual(['default', 'run', 'serve', 'wrapped'].map(edge));
  });

  it('keeps the import a reference when the file reads a name further along an alias chain', () => {
    const exports = {
      aliases: [
        { local: 'handle', exported: 'serve' },
        { local: 'serve', exported: 'wrapped' },
      ],
      locals: [{ local: 'serve', exported: 'default' }],
    };

    expect(linksOf({ exports, referenced: ['wrapped'] })).toEqual({
      edges: [],
      references: [{ specifier: './api', imported: 'handle' }],
    });
  });

  it('stops on aliases that point at each other', () => {
    const exports = {
      aliases: [
        { local: 'second', exported: 'first' },
        { local: 'first', exported: 'second' },
      ],
    };

    expect(linksOf({ exports }).edges).toEqual([]);
  });

  it('limits a reference to the members read, unless the module also passes the import on', () => {
    const members = new Map([['handle', ['run']]]);
    const passedOn = { locals: [{ local: 'handle', exported: 'handle' }] };

    expect(linksOf({ referenced: ['handle'], members }).references).toEqual([
      { specifier: './api', imported: 'handle', members: ['run'] },
    ]);
    expect(linksOf({ referenced: ['handle'], members, exports: passedOn }).references).toEqual([
      { specifier: './api', imported: 'handle' },
    ]);
  });
});

describe('the declarations a reference reaches', () => {
  const modules = {
    '/main.ts': [named('api', '/api.ts', EVERYTHING, { namespace: true })],
    '/barrel.ts': [named('api', '/main.ts')],
  };

  function reached(reference: Reference) {
    const used = graphOf(modules).usedBy([reference]);
    return ['handle', 'other'].filter((name) => isCovered(used, { file: '/api.ts', name }));
  }

  it('takes every member of a namespace that is read as a whole', () => {
    expect(reached({ source: '/main.ts', imported: 'api' })).toEqual(['handle', 'other']);
  });

  it('takes only the members read through a namespace, also through a barrel', () => {
    expect(reached({ source: '/main.ts', imported: 'api', members: ['handle'] })).toEqual([
      'handle',
    ]);
    expect(reached({ source: '/barrel.ts', imported: 'api', members: ['other'] })).toEqual([
      'other',
    ]);
  });

  it('reads every export of a namespace import, and no unnamed member of a named one', () => {
    const { references } = moduleLinks({
      imports: [
        { specifier: './space', defaultName: undefined, namespaceName: 'space', named: [] },
        {
          specifier: './one',
          defaultName: undefined,
          namespaceName: undefined,
          named: [{ local: 'one', imported: 'one' }],
        },
      ],
      dynamicImports: [],
      exports: { locals: [], aliases: [], reexports: [], namespaces: [] },
      referenced: ['space', 'one'],
      members: new Map([['one', ['a', undefined]]]),
    });

    expect(references).toEqual([
      { specifier: './space', imported: EVERYTHING },
      { specifier: './one', imported: 'one', members: ['a'] },
    ]);
  });
});
