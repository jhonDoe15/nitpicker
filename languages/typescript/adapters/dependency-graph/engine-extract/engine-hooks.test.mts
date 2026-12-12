import path from 'node:path';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fieldOf, listOf } from '../../../../../shared/values/readers.mts';
import type { EngineExtraction } from './engine-dependencies.mts';

import {
  engineFile,
  readsLikeEngine,
  withEngineJavaScriptExtract,
  withEngineResolve,
  withEngineSources,
  withEngineTypeScriptExtract,
} from './engine-hooks.mts';
import type { engineExtraction } from './engine-dependencies.mts';

const engine = vi.fn<typeof engineExtraction>();

const metadataUrl = URL.parse(
  '../extract/transpile/meta.mjs',
  import.meta.resolve('dependency-cruiser'),
);
if (metadataUrl === null) {
  throw new Error('Cannot locate dependency-cruiser extraction metadata');
}
const metadata: unknown = await import(metadataUrl.href);
const scannableExtensions = listOf(fieldOf(metadata, 'scannableExtensions'));
const tsconfigPlugin = { constructor: { name: 'TsconfigPathsPlugin' } };
const foreignPlugin = { constructor: { name: 'ForeignPlugin' } };

const READ_OPTIONS = {
  moduleSystems: ['es6', 'cjs', 'tsd', 'amd'],
  exoticRequireStrings: [],
  baseDir: '/project',
};
const TRANSPILE = { tsConfig: { options: { module: 99, target: 2 } } };

const EXTRACTION: EngineExtraction = {
  dependencies: [
    {
      dynamic: false,
      module: './b',
      moduleSystem: 'es6',
      exoticallyRequired: false,
      dependencyTypes: ['import'],
    },
    {
      dynamic: false,
      module: 'fs',
      moduleSystem: 'cjs',
      exoticallyRequired: false,
      dependencyTypes: ['require'],
    },
  ],
  kept: [{ module: './b', dynamic: false }],
  resolved: new Map([
    ['./b', '/project/b.ts'],
    ['pkg', '/project/node_modules/pkg/index.js'],
  ]),
  missing: new Set(['./gone']),
};

const SOURCES = ['a.ts', 'b.d.ts', 'c.mjs', 'd.json', 'e.d.mts'];

function gathered(options: Record<string, unknown>): string[] {
  return withEngineSources(() => SOURCES, engine)([], options);
}

function requests(options: Record<string, unknown>, transpileOptions: unknown): unknown[] {
  gathered(options);
  engineFile(options, 'a.ts', transpileOptions);
  return engine.mock.calls.map(([request]) => request);
}

const fallback = vi.fn(() => ['from dependency-cruiser']);

beforeEach(() => {
  engine.mockReset();
  engine.mockReturnValue(new Map([['a.ts', EXTRACTION]]));
  fallback.mockClear();
});

describe('reading like the engine', () => {
  it('matches only the default module systems with no exotic or extra detection', () => {
    expect(readsLikeEngine(READ_OPTIONS)).toBe(true);
    expect(readsLikeEngine({ ...READ_OPTIONS, exoticRequireStrings: ['want'] })).toBe(false);
    expect(readsLikeEngine({ ...READ_OPTIONS, detectJSDocImports: true })).toBe(false);
    expect(readsLikeEngine({ ...READ_OPTIONS, detectProcessBuiltinModuleCalls: true })).toBe(false);
    expect(readsLikeEngine({ ...READ_OPTIONS, moduleSystems: ['es6', 'cjs'] })).toBe(false);
  });
});

describe('gathering sources for the engine', () => {
  it('hands the code files that are not declarations to the engine', () => {
    expect(gathered(READ_OPTIONS)).toEqual(SOURCES);
    expect(engine).not.toHaveBeenCalled();
    expect(requests(READ_OPTIONS, TRANSPILE)).toEqual([
      {
        baseDirectory: '/project',
        files: ['a.ts', 'c.mjs'],
        extensions: scannableExtensions,
        transpile: '',
        paths: [],
      },
    ]);
  });

  it('passes custom extensions to the engine', () => {
    const options = { ...READ_OPTIONS, enhancedResolveOptions: { extensions: ['.mts'] } };
    expect(requests(options, TRANSPILE)).toEqual([
      {
        baseDirectory: '/project',
        files: ['a.ts', 'c.mjs'],
        extensions: ['.mts'],
        transpile: '',
        paths: [],
      },
    ]);
  });

  it('uses the working directory when there is no base directory', () => {
    expect(requests({ ...READ_OPTIONS, baseDir: undefined }, TRANSPILE)).toEqual([
      {
        baseDirectory: process.cwd(),
        files: ['a.ts', 'c.mjs'],
        extensions: scannableExtensions,
        transpile: '',
        paths: [],
      },
    ]);
  });

  it('leaves the engine out when the options read differently', () => {
    expect(requests({ ...READ_OPTIONS, detectJSDocImports: true }, TRANSPILE)).toEqual([]);
  });

  it('hands the engine no path mapping when the tsconfig does not load', () => {
    const options = {
      ...READ_OPTIONS,
      tsConfig: { fileName: path.parse(import.meta.dirname).root },
    };

    expect(requests(options, TRANSPILE)).toEqual([
      {
        baseDirectory: '/project',
        files: ['a.ts', 'c.mjs'],
        extensions: scannableExtensions,
        transpile: '',
      },
    ]);
  });

  it('extracts once, with the profile of the transpile options the first file is read with', () => {
    gathered(READ_OPTIONS);
    const fields = { tsConfig: { options: { module: 99, target: 9 } } };

    expect(engineFile(READ_OPTIONS, 'a.ts', fields)).toBe(EXTRACTION);
    expect(engineFile(READ_OPTIONS, 'a.ts', fields)).toBe(EXTRACTION);
    expect(engineFile(READ_OPTIONS, 'a.ts', TRANSPILE)).toBeUndefined();
    expect(engine.mock.calls.map(([request]) => request.transpile)).toEqual(['fields']);
  });

  it('extracts without a profile for transpile options the engine does not follow', () => {
    gathered(READ_OPTIONS);
    const unsupported = { tsConfig: { options: { module: 1 } } };

    expect(engineFile(READ_OPTIONS, 'a.ts', unsupported)).toBeUndefined();
    expect(engineFile(READ_OPTIONS, 'a.ts', TRANSPILE)).toBeUndefined();
    expect(engine.mock.calls.map(([request]) => request.transpile)).toEqual(['']);
  });

  it('extracts without a profile when a name is resolved before any file is read', () => {
    gathered(READ_OPTIONS);
    withEngineResolve(() => 'from enhanced-resolve')('./b', '/project', {});

    expect(engineFile(READ_OPTIONS, 'a.ts', TRANSPILE)).toBe(EXTRACTION);
    expect(engine.mock.calls.map(([request]) => request.transpile)).toEqual(['']);
  });
});

describe('extracting with the engine', () => {
  it('answers TypeScript files with copies of what the engine found', () => {
    gathered(READ_OPTIONS);
    const extract = withEngineTypeScriptExtract(fallback);
    const answered = extract(READ_OPTIONS, 'a.ts', TRANSPILE);

    expect(answered).toEqual(EXTRACTION.dependencies);
    expect(answered[0]).not.toBe(EXTRACTION.dependencies[0]);
    expect(fallback).not.toHaveBeenCalled();
  });

  it('falls back for files the engine did not read or options it does not match', () => {
    gathered(READ_OPTIONS);
    const extract = withEngineTypeScriptExtract(fallback);

    expect(extract(READ_OPTIONS, 'c.mjs', TRANSPILE)).toEqual(['from dependency-cruiser']);
    expect(extract({ ...READ_OPTIONS, detectJSDocImports: true }, 'a.ts', TRANSPILE)).toEqual([
      'from dependency-cruiser',
    ]);
    expect(extract(READ_OPTIONS, 'a.ts', { tsConfig: { options: { module: 1 } } })).toEqual([
      'from dependency-cruiser',
    ]);
    expect(extract(READ_OPTIONS, 'a.ts', { tsConfig: { options: { module: 199 } } })).toEqual([
      'from dependency-cruiser',
    ]);
  });

  it('answers JavaScript extraction from the kept list only for pre-compilation dependencies', () => {
    gathered(READ_OPTIONS);
    const extract = withEngineJavaScriptExtract(fallback);
    const specified = { ...READ_OPTIONS, tsPreCompilationDeps: 'specify' };

    expect(extract(specified, 'a.ts', TRANSPILE)).toEqual([{ module: './b', dynamic: false }]);
    expect(extract(specified, 'c.mjs', TRANSPILE)).toEqual(['from dependency-cruiser']);
    expect(extract(READ_OPTIONS, 'a.ts', TRANSPILE)).toEqual(['from dependency-cruiser']);
  });
});

describe('resolving bare names with the engine', () => {
  const BARE_OPTIONS = {
    symlinks: false,
    extensions: scannableExtensions,
    modules: ['node_modules', 'node_modules/@types'],
    exportsFields: [],
    plugins: [],
  };
  const original = vi.fn(() => 'from enhanced-resolve');

  beforeEach(() => {
    original.mockClear();
    gathered(READ_OPTIONS);
  });

  it.skipIf(path.sep !== '/')('answers a package name when there is no tsconfig plugin', () => {
    expect(withEngineResolve(original)('pkg', '/project', BARE_OPTIONS)).toBe(
      '/project/node_modules/pkg/index.js',
    );
    expect(original).not.toHaveBeenCalled();
  });

  it.each([
    ['other module folders', { ...BARE_OPTIONS, modules: ['node_modules'] }],
    ['exports fields', { ...BARE_OPTIONS, exportsFields: ['exports'] }],
    [
      'a tsconfig plugin the engine was not told about',
      { ...BARE_OPTIONS, plugins: [tsconfigPlugin] },
    ],
    ['roots', { ...BARE_OPTIONS, roots: ['/project'] }],
    ['relative names preferred', { ...BARE_OPTIONS, preferRelative: true }],
    ['a fallback map', { ...BARE_OPTIONS, fallback: { nope: './b' } }],
    ['per-dependency options', { ...BARE_OPTIONS, byDependency: { esm: {} } }],
  ])('asks enhanced-resolve about a package name with %s', (_name, options) => {
    expect(withEngineResolve(original)('pkg', '/project', options)).toBe('from enhanced-resolve');
  });
});

describe('resolving relative names with the engine', () => {
  const RESOLVE_OPTIONS = {
    symlinks: false,
    extensions: scannableExtensions,
    plugins: [tsconfigPlugin],
  };
  const original = vi.fn(() => 'from enhanced-resolve');

  beforeEach(() => {
    original.mockClear();
    gathered(READ_OPTIONS);
  });

  it.skipIf(path.sep !== '/')(
    'answers a name the engine resolved from the directory of the file',
    () => {
      const resolve = withEngineResolve(original);

      expect(resolve('./b', '/project', RESOLVE_OPTIONS, 'cruise')).toBe('/project/b.ts');
      expect(resolve('./b', '/project/', RESOLVE_OPTIONS)).toBe('/project/b.ts');
      expect(resolve('./b', '/project', { ...RESOLVE_OPTIONS, mainFiles: ['index'] })).toBe(
        '/project/b.ts',
      );
      expect(original).not.toHaveBeenCalled();
    },
  );

  it.skipIf(path.sep !== '/')('fails a name the engine found nothing for', () => {
    expect(() => withEngineResolve(original)('./gone', '/project', RESOLVE_OPTIONS)).toThrow(
      "Can't resolve './gone'",
    );
    expect(
      withEngineResolve(original)('./gone', '/project', { ...RESOLVE_OPTIONS, symlinks: true }),
    ).toBe('from enhanced-resolve');
  });

  it('asks enhanced-resolve about names the engine did not answer', () => {
    const resolve = withEngineResolve(original);

    expect(resolve('./other', '/project', RESOLVE_OPTIONS)).toBe('from enhanced-resolve');
    expect(resolve('./b', '/elsewhere', RESOLVE_OPTIONS)).toBe('from enhanced-resolve');
  });

  it.each([
    ['other extensions', { ...RESOLVE_OPTIONS, extensions: ['.ts'] }],
    ['symlinks followed', { ...RESOLVE_OPTIONS, symlinks: true }],
    ['an alias', { ...RESOLVE_OPTIONS, alias: { '@': '/project/src' } }],
    ['a foreign plugin', { ...RESOLVE_OPTIONS, plugins: [foreignPlugin] }],
    ['another caching context', RESOLVE_OPTIONS, 'manifest'],
    ['custom main files', { ...RESOLVE_OPTIONS, mainFiles: ['entry'] }],
    ['explicit extensions', { ...RESOLVE_OPTIONS, enforceExtension: true }],
    ['fully specified inputs', { ...RESOLVE_OPTIONS, fullySpecified: true }],
    ['custom main fields', { ...RESOLVE_OPTIONS, mainFields: ['module'] }],
    ['no main files', { ...RESOLVE_OPTIONS, mainFiles: [] }],
    ["enhanced-resolve's own tsconfig", { ...RESOLVE_OPTIONS, tsconfig: '/project/tsconfig.json' }],
    ['custom description files', { ...RESOLVE_OPTIONS, descriptionFiles: ['component.json'] }],
  ])('asks enhanced-resolve with %s', (_name, options, context?: string) => {
    expect(withEngineResolve(original)('./b', '/project', options, context)).toBe(
      'from enhanced-resolve',
    );
  });
});
