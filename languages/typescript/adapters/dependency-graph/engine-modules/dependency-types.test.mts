import { mkdtempSync, realpathSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { fieldOf, fieldsOf } from '../../../../../shared/values/readers.mts';
import { writeFileTree } from '../../test-support/file-tree.mts';
import {
  dependencyTypesOf,
  extensionOf,
  isExternalModule,
  packageRoot,
  patternTest,
} from './dependency-types.mts';
import {
  type Dependency,
  type EngineAccess,
  type FileRequest,
  engineDependencies,
  followableExtensions,
  relativeTo,
} from './file-dependencies.mts';
import { manifestCache, manifestFor, mergedManifests } from './manifests.mts';

const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-dependency-types-')));

writeFileTree(root, {
  'package.json': JSON.stringify({
    workspaces: ['packages/*'],
    dependencies: { far: '1' },
    bundleDependencies: true,
  }),
  'packages/a/package.json': JSON.stringify({ dependencies: { near: '1' } }),
  'packages/broken/package.json': '{',
  'empty/inner/keep.txt': '',
});

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

function manifestOf(relative: string, combined: boolean): unknown {
  return manifestFor(
    { fileDirectory: path.join(root, relative), baseDirectory: root },
    combined,
    manifestCache(),
  );
}

function context(manifest: unknown) {
  return {
    manifest,
    resolveOptions: {},
    baseDirectory: root,
    transpileOptions: {},
    matches: patternTest(),
  };
}

function typesOf(name: string, resolved: string, manifest: unknown): unknown[] {
  return dependencyTypesOf(
    { resolved, coreModule: false, couldNotResolve: false, dependencyTypes: ['import'] },
    name,
    context(manifest),
  );
}

describe('dependency types of resolved names', () => {
  it('reads the closest manifest and stops at one that does not parse', () => {
    expect(manifestOf('packages/a/src', false)).toEqual({
      dependencies: { near: '1' },
    });
    expect(manifestOf('packages/broken/src', false)).toBeUndefined();
  });

  it('lists every dependency as bundled when the manifest bundles them all', () => {
    const manifest = manifestOf('src', false);

    expect(typesOf('far', 'node_modules/far/index.js', manifest)).toEqual([
      'npm',
      'npm-bundled',
      'import',
    ]);
  });

  it('merges manifests from the file up to the base folder, the closest one winning', () => {
    const manifest = manifestOf('packages/a/src', true);

    expect(typesOf('near', 'node_modules/near/index.js', manifest)).toEqual(['npm', 'import']);
    expect(typesOf('far', 'node_modules/far/index.js', manifest)).toEqual([
      'npm',
      'npm-bundled',
      'import',
    ]);
    expect(typesOf('a', 'packages/a/index.ts', manifest)).toEqual([
      'aliased',
      'aliased-workspace',
      'local',
      'import',
    ]);
  });

  it('fails on a workspaces object in the closest manifest, as dependency-cruiser does', () => {
    expect(() => mergedManifests({ workspaces: { packages: ['a'] } }, {})).toThrow(TypeError);
  });

  it('tells external modules and package roots apart', () => {
    expect(isExternalModule('node_modules/x/index.js')).toBe(true);
    expect(isExternalModule('src/x.ts', [path.join(root, 'src')], root)).toBe(true);
    expect(isExternalModule('', ['node_modules'])).toBe(false);
    expect(packageRoot('@scope/name/deep')).toBe('@scope/name');
    expect(packageRoot('@scope')).toBe('@scope');
    expect(packageRoot('name/deep')).toBe('name');
  });

  it('marks unresolved names unknown and names outside module folders undetermined', () => {
    const unresolved = dependencyTypesOf(
      { resolved: 'gone', coreModule: false, couldNotResolve: true },
      'gone',
      context(undefined),
    );

    expect(unresolved).toEqual(['unknown']);
    expect(typesOf('odd', 'vendor/odd.js', null)).toEqual(['undetermined', 'import']);
  });
});

type Extra = {
  coreModule?: boolean;
  resolveOptions?: Record<string, unknown>;
  transpileOptions?: unknown;
};
type Row = [name: string, resolved: string, expected: string[], manifest?: unknown, extra?: Extra];

const TS = ['aliased', 'aliased-tsconfig'];
const BASE_URL = [...TS, 'aliased-tsconfig-base-url', 'local'];
const NPM = 'node_modules/x/i.js';
const withTs = (options: unknown) => ({ transpileOptions: { tsConfig: { options } } });
const withModules = (modules: string[]) => ({ resolveOptions: { modules } });
const noImports = { imports: { '#i': 'x' } };
const callable = Object.assign(() => 1, { x: 1 });

const ROWS: readonly Row[] = [
  ['./x', 'src/x.ts', ['local']],
  ['..', 'x.ts', ['local']],
  [
    '@app/x',
    'src/x.ts',
    ['aliased', 'aliased-webpack', 'local'],
    {},
    { resolveOptions: { alias: { '@app': 1 } } },
  ],
  ['lib/a', 'src/lib/a.ts', BASE_URL, {}, withTs({ baseUrl: 'src' })],
  ['lib', 'src/lib/index.ts', BASE_URL, {}, withTs({ baseUrl: 'src' })],
  ['lib/bin', 'src/lib/bin', BASE_URL, {}, withTs({ baseUrl: 'src' })],
  ['zzz', 'src/a.ts', ['undetermined'], {}, withTs({ baseUrl: 'src' })],
  ['zzz', 'zzz', ['undetermined'], {}, withTs({ baseUrl: 'src' })],
  ['zzz', 'a.ts', ['undetermined'], {}, withTs({ baseUrl: '' })],
  ['zzz', 'a.ts', ['undetermined'], {}, withTs({ baseUrl: 1 })],
  [
    '~/x',
    'src/x.ts',
    [...TS, 'aliased-tsconfig-paths', 'local'],
    {},
    withTs({ paths: { '~/*': 1 } }),
  ],
  ['#i/t', 'src/t.ts', ['aliased', 'aliased-subpath-import', 'local'], { imports: { '#i/*': 1 } }],
  ['#zzz', 'z.ts', ['undetermined'], noImports],
  [
    'a',
    'packages/a/i.ts',
    ['aliased', 'aliased-workspace', 'local'],
    { workspaces: ['packages/'] },
  ],
  ['a', '1/a.ts', ['aliased', 'aliased-workspace', 'local'], { workspaces: { packages: [1] } }],
  ['a', 'other/a.ts', ['undetermined'], { workspaces: ['packages'] }],
  ['a', 'other/a.ts', ['undetermined'], { workspaces: [] }],
  ['fs', 'fs', ['core'], {}, { coreModule: true }],
  ['x', NPM, ['npm'], { dependencies: { x: '1' } }],
  ['x', NPM, ['npm-unknown'], undefined],
  ['x', NPM, ['npm-no-pkg'], {}],
  ['x/deep', NPM, ['npm-no-pkg'], { extraDependencies: { x: 1 } }],
  ['x', NPM, ['npm-dev'], { devDependencies: { '@types/x': '1' } }],
  [
    'x',
    NPM,
    ['npm-peer'],
    { peerDependencies: { '@types/x': 1 } },
    withModules(['node_modules', '@types']),
  ],
  ['x', NPM, ['npm-no-pkg'], { devDependencies: { '@types/x': 1 } }, withModules(['node_modules'])],
  ['x', 'vendor/x.js', ['localmodule'], {}, withModules(['vendor'])],
  ['x', NPM, ['npm', 'npm-bundled'], { dependencies: { x: 1 }, bundleDependencies: ['x'] }],
  ['x', NPM, ['npm'], { dependencies: { x: 1 }, bundledDependencies: [] }],
  ['x', NPM, ['npm-optional'], { dependencies: 'x', optionalDependencies: callable }],
];

describe('dependency types of every kind of name', () => {
  it.each(ROWS)('types %s resolved to %s as %j', (name, resolved, expected, manifest, extra) => {
    const found = { resolved, coreModule: extra?.coreModule === true, couldNotResolve: false };

    expect(dependencyTypesOf(found, name, { ...context(manifest), ...extra })).toEqual(expected);
  });

  it('fails like dependency-cruiser on lists that are not lists', () => {
    const external = { resolved: NPM, coreModule: false, couldNotResolve: false };

    expect(() => dependencyTypesOf(external, 'x', context({ dependencies: undefined }))).toThrow(
      'Cannot convert undefined or null to object',
    );
    expect(() => dependencyTypesOf(external, 'x', context({ bundledDependencies: true }))).toThrow(
      'bundledDependencies.includes is not a function',
    );
  });

  it('knows declaration and coffee extensions', () => {
    expect(extensionOf('a.d.ts')).toBe('.d.ts');
    expect(extensionOf('a.d.mts')).toBe('.d.mts');
    expect(extensionOf('a.coffee.md')).toBe('.coffee.md');
    expect(extensionOf('a.ts')).toBe('.ts');
    expect(packageRoot('')).toBe('');
    expect(packageRoot('.')).toBe('.');
  });

  it('compiles a pattern once and reuses it', () => {
    const matches = patternTest();

    expect(matches('^a', 'ab')).toBe(true);
    expect(matches('^a', 'ba')).toBe(false);
  });
});

describe('manifest lookups', () => {
  const nested = (directory: string) => ({
    fileDirectory: path.join(root, directory),
    baseDirectory: root,
  });

  it('serves a directory below a looked-up one from the cache', () => {
    const cache = manifestCache();

    expect(manifestFor(nested('packages/a/src'), false, cache)).toEqual({
      dependencies: { near: '1' },
    });
    expect(manifestFor(nested('packages/a/src/deep'), false, cache)).toEqual({
      dependencies: { near: '1' },
    });
  });

  it('merges once per directory and finds nothing in a base without manifests', () => {
    const cache = manifestCache();
    const directories = {
      fileDirectory: path.join(root, 'empty/inner'),
      baseDirectory: path.join(root, 'empty'),
    };

    expect(manifestFor(directories, true, cache)).toBeUndefined();
    expect(manifestFor(directories, true, cache)).toBeUndefined();
    expect(cache.combined.size).toBe(1);
  });

  it('refuses a base folder that does not hold the file or that ends in a separator', () => {
    const outside = { fileDirectory: root, baseDirectory: path.join(root, 'packages') };
    const trailing = { fileDirectory: root + path.sep, baseDirectory: root + path.sep };

    expect(() => manifestFor(outside, true, manifestCache())).toThrow(
      `Unusual baseDir passed to package reading function: '${outside.baseDirectory}'`,
    );
    expect(() => manifestFor(trailing, true, manifestCache())).toThrow(
      `Unusual baseDir passed to package reading function: '${trailing.baseDirectory}'`,
    );
  });

  it('walks to the root when the base folder is not among the parents', () => {
    const directories = { fileDirectory: path.join(root, 'packages/a'), baseDirectory: '' };
    const dependencies = fieldsOf(
      fieldOf(manifestFor(directories, true, manifestCache()), 'dependencies'),
    );

    expect(dependencies['near']).toBe('1');
  });

  it('merges lists and keeps only dependency-like fields', () => {
    expect(mergedManifests({ imports: { '#a': 'x' } }, 5)).toEqual({ imports: { '#a': 'x' } });
    expect(mergedManifests(5, { imports: { '#b': 'y' }, name: 'n' })).toEqual({
      imports: { '#b': 'y' },
    });
    expect(mergedManifests({ workspaces: ['a'] }, { workspaces: ['a', 'b'] })).toEqual({
      workspaces: ['a', 'b'],
    });
  });
});

const at = (relative: string) => path.join(root, relative);
const engineFile = vi.fn<EngineAccess['file']>();
const engineAnswer = vi.fn<EngineAccess['answer']>();
const fallback = vi.fn(() => ({ resolved: 'fallback.ts', followable: true }));
const answers = new Map<string, string | { missing: true }>();

function dep(module: string, extra: Record<string, unknown> = {}) {
  return {
    dynamic: false,
    module,
    moduleSystem: 'es6',
    exoticallyRequired: false as const,
    dependencyTypes: ['import'],
    ...extra,
  };
}

function requestOf(cruise: Record<string, unknown>, resolve: Record<string, unknown>): FileRequest {
  const resolveOptions = { extensions: ['.ts', '.json'], ...resolve };

  return {
    fileName: 'src/a.ts',
    cruiseOptions: { baseDir: root, moduleSystems: ['es6', 'cjs'], ...cruise },
    resolveOptions,
    transpileOptions: {},
    resolve: fallback,
    lookups: {
      engine: { file: engineFile, answer: engineAnswer },
      matches: patternTest(),
      manifests: manifestCache(),
      followable: followableExtensions(resolveOptions),
      relative: relativeTo(root),
    },
  };
}

function cruiseOf(
  found: readonly ReturnType<typeof dep>[],
  cruise: Record<string, unknown> = {},
  resolve: Record<string, unknown> = {},
) {
  const kept = found.map(({ module, dynamic }) => ({ module, dynamic }));
  engineFile.mockReturnValue({
    dependencies: found,
    kept,
    resolved: new Map(),
    missing: new Set(),
  });
  engineAnswer.mockImplementation(({ moduleName }) => {
    const answer = answers.get(moduleName);

    return typeof answer === 'string' ? { resolved: at(answer) } : answer;
  });

  return engineDependencies(requestOf(cruise, resolve)) ?? [];
}

const view = (found: readonly Dependency[]) =>
  found.map((item) => [item.module, item['resolved'], item['followable'], item['dependencyTypes']]);

describe('dependencies of one file from the engine', () => {
  beforeEach(() => {
    answers.clear();
    fallback.mockClear();
  });

  it('leaves a file the engine did not read to dependency-cruiser', () => {
    engineFile.mockReturnValue(undefined);

    expect(engineDependencies(requestOf({}, {}))).toBeUndefined();
  });

  it('resolves core modules, files, missing names and names the engine cannot answer', () => {
    answers.set('./b', 'src/b.ts');
    answers.set('./data.json', 'src/data.json');
    answers.set('gone', { missing: true });
    answers.set('old.js', { missing: true });
    answers.set('raw', 'src/raw\u0000#frag.ts');

    const found = cruiseOf([
      dep('./b'),
      dep('./data.json'),
      dep('node:fs'),
      dep('node:test'),
      dep('bun:sqlite'),
      dep('gone'),
      dep('old.js'),
      dep('loader!raw'),
      dep('node:fs', { moduleSystem: 'amd' }),
    ]);

    expect(view(found)).toEqual([
      ['./b', 'src/b.ts', true, ['local', 'import']],
      ['./data.json', 'src/data.json', false, ['local', 'import']],
      ['bun:sqlite', 'bun:sqlite', false, ['core', 'import']],
      ['fs', 'fs', false, ['core', 'import']],
      ['gone', 'gone', false, ['unknown']],
      ['loader!raw', 'src/raw#frag.ts', true, ['undetermined', 'import']],
      ['node:test', 'node:test', false, ['core', 'import']],
      ['old.js', 'fallback.ts', true, ['import']],
    ]);
    expect(fallback).toHaveBeenCalledTimes(1);
  });

  it('names protocol and mime type attributes and unwraps loader prefixes', () => {
    const found = cruiseOf([dep('data:text/javascript,x'), dep('file:abc'), dep('bun:foo')]);

    expect(found.map((item) => [item.module, item['protocol'], item['mimeType']])).toEqual([
      ['data:x', 'data:', 'text/javascript'],
      ['file:abc', 'file:', undefined],
      ['foo', 'bun:', undefined],
    ]);
  });

  it('marks dependencies that disappear on compilation and keeps one per module system and kind', () => {
    const typeOnly = dep('./b', { dependencyTypes: ['type-only'] });
    const found = [dep('./b'), dep('./b'), typeOnly, dep('./c'), dep('./c', { dynamic: true })];
    engineFile.mockReturnValue({
      dependencies: found,
      kept: [{ module: './b', dynamic: false }],
      resolved: new Map(),
      missing: new Set(),
    });

    const result = engineDependencies(requestOf({}, {})) ?? [];

    expect(
      result.map((item) => [item.module, item['preCompilationOnly'], item['dependencyTypes']]),
    ).toEqual([
      ['./b', false, ['import']],
      ['./b', false, ['type-only']],
      ['./c', true, ['import', 'pre-compilation-only']],
    ]);
  });

  it('types package names from the combined manifests', () => {
    answers.set('far', 'node_modules/far/index.js');

    const found = cruiseOf([dep('far')], {}, { combinedDependencies: true });

    expect(view(found)).toEqual([
      ['far', 'node_modules/far/index.js', false, ['npm', 'npm-bundled', 'import']],
    ]);
  });

  it('decides what counts as a built-in module from the options', () => {
    answers.set('extra', 'src/extra.ts');
    answers.set('fs', 'src/fs.ts');
    const names = [dep('extra'), dep('custom'), dep('fs')];
    const override = cruiseOf(names, {}, { builtInModules: { override: ['custom'] } });
    const added = cruiseOf(names, {}, { builtInModules: { add: ['extra'] } });

    expect(view(override).map(([name, , , types]) => [name, types])).toEqual([
      ['custom', ['core', 'import']],
      ['extra', ['undetermined', 'import']],
      ['fs', ['undetermined', 'import']],
    ]);
    expect(view(added).map(([name, , , types]) => [name, types])).toEqual([
      ['custom', ['import']],
      ['extra', ['core', 'import']],
      ['fs', ['core', 'import']],
    ]);
  });

  it('skips following what do-not-follow names by path or by dependency type', () => {
    answers.set('./b', 'src/b.ts');
    answers.set('./c', 'src/c.ts');
    answers.set('pkg', 'node_modules/pkg/i.js');
    const names = [dep('./b'), dep('./c'), dep('pkg')];
    const byPath = cruiseOf(names, { doNotFollow: { path: 'b\\.ts$' } });
    const byType = cruiseOf(names, { doNotFollow: { dependencyTypes: ['npm-no-pkg'], path: '' } });
    const none = cruiseOf(names, { doNotFollow: { dependencyTypes: [] } });
    const flags = (found: readonly Dependency[]) =>
      found.map((item) => [item.module, item['followable'], item['matchesDoNotFollow']]);

    expect(flags(byPath)).toEqual([
      ['./b', false, true],
      ['./c', true, false],
      ['pkg', false, false],
    ]);
    expect(flags(byType)).toEqual([
      ['./b', true, false],
      ['./c', true, false],
      ['pkg', false, true],
    ]);
    expect(flags(none)).toEqual([
      ['./b', true, false],
      ['./c', true, false],
      ['pkg', false, false],
    ]);
  });

  it('keeps what exclude does not match and include-only does', () => {
    answers.set('./b', 'src/b.ts');
    answers.set('./c', 'lib/c.ts');
    const names = [dep('./b'), dep('./c')];
    const modules = (found: readonly Dependency[]) => found.map((item) => item.module);

    expect(modules(cruiseOf(names, { exclude: { path: '^lib' } }))).toEqual(['./b']);
    expect(modules(cruiseOf(names, { includeOnly: { path: '^lib' } }))).toEqual(['./c']);
    expect(modules(cruiseOf(names, { includeOnly: { path: '' }, exclude: 'x' }))).toEqual([
      './b',
      './c',
    ]);
  });
});
