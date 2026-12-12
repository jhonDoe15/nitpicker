import { mkdtempSync, realpathSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { fieldOf, fieldsOf, listOf } from '../../../../../shared/values/readers.mts';
import { typescriptApi } from '../../typed/typescript-program.mts';
import { writeFileTree } from '../../test-support/file-tree.mts';
import { SKIPPED_FILE_MARKER, STDERR_OUTPUT } from '../shared-graph/cruiser-process.mts';
import {
  type CruiserExtract,
  type CruiserParts,
  type EngineHooks,
  assemblesLikeEngine,
  withEngine,
  withEngineModules,
} from './module-walk.mts';

type Call = (...args: unknown[]) => unknown;

const SWITCHED_ON = { environment: {}, plugAndPlay: false };
const hasEngine = findEngine(process.env) !== undefined;
const ts = typescriptApi();
const CRUISER = new URL('../', import.meta.resolve('dependency-cruiser'));
const DEPENDENCY_PATH = '(?:^|/)(?:node_modules|\\.yarn)(?:/|$)|^dist(?:/|$)';
const EXTENSIONS = ['.ts', '.tsx', '.mts', '.cts', '.js', '.jsx', '.mjs', '.cjs', '.json'];

const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-engine-modules-')));

writeFileTree(root, {
  'package.json': JSON.stringify({
    name: 'root',
    workspaces: ['packages/*'],
    imports: { '#internal/*': './src/internal/*.ts' },
    dependencies: { pkg: '1', bundled: '1' },
    devDependencies: { tool: '1' },
    peerDependencies: { peer: '1' },
    optionalDependencies: { maybe: '1' },
    bundleDependencies: ['bundled'],
  }),
  'tsconfig.json': JSON.stringify({
    compilerOptions: {
      module: 'ESNext',
      lib: ['ES2022'],
      types: [],
      baseUrl: '.',
      paths: { '~/*': ['src/*'] },
    },
  }),
  'src/main.ts': [
    "import { b } from './b';",
    "import type { T } from './types';",
    "import data from './data.json';",
    "import fs from 'node:fs';",
    "import path from 'path';",
    "import test from 'node:test';",
    "import pkg from 'pkg';",
    "import sub from 'pkg/sub';",
    "import tool from 'tool';",
    "import peer from 'peer';",
    "import maybe from 'maybe';",
    "import bundled from 'bundled';",
    "import typed from 'typed';",
    "import undeclared from 'undeclared';",
    "import gone from 'gone';",
    "import mapped from '~/mapped';",
    "import based from 'src/based';",
    "import shared from 'shared';",
    "import internal from '#internal/thing';",
    "import retried from './retried.js';",
    "import view from './view.jsx';",
    "import here from '.';",
    "import built from '../dist/out';",
    "const lazy = () => import('./lazy');",
    "const required = require('./required');",
    'export { b, data, fs, path, test, pkg, sub, tool, peer, maybe, bundled, typed, undeclared };',
    'export { gone, mapped, based, shared, internal, retried, view, here, built, lazy, required };',
    'export type { T };',
  ],
  'src/b.ts': "import { main } from './main';\nexport const b = main;\n",
  'src/types.ts': 'export type T = string;\n',
  'src/data.json': '{}',
  'src/mapped.ts': "export default './b';\n",
  'src/based.ts': 'export default 1;\n',
  'src/retried.ts': 'export default 1;\n',
  'src/view.jsx': "import { b } from './b';\nexport default b;\n",
  'src/lazy.ts': 'export default 1;\n',
  'src/required.cjs': "module.exports = require('./b');\n",
  'src/index.ts': '/// <reference path="./ambient.d.ts" />\nexport default 1;\n',
  'src/ambient.d.ts': "import type { T } from './types';\nexport type A = T;\n",
  'src/internal/thing.ts': 'export default 1;\n',
  'dist/out.ts': 'export default 1;\n',
  'packages/shared/package.json': JSON.stringify({ name: 'shared', main: 'index.ts' }),
  'packages/shared/index.ts': "import pkg from 'pkg';\nexport default pkg;\n",
  'node_modules/pkg/package.json': JSON.stringify({ name: 'pkg', main: 'index.js' }),
  'node_modules/pkg/index.js': "require('./inner');\n",
  'node_modules/pkg/inner.js': '',
  'node_modules/pkg/sub.js': '',
  'node_modules/tool/index.js': '',
  'node_modules/peer/index.js': '',
  'node_modules/maybe/index.js': '',
  'node_modules/bundled/index.js': '',
  'node_modules/undeclared/index.js': '',
  'node_modules/@types/typed/index.d.ts': 'export {};\n',
  'node_modules/shared/package.json': JSON.stringify({ name: 'shared', main: 'index.ts' }),
  'node_modules/shared/index.ts': 'export default 1;\n',
  'skips/a.ts': "import '../chain/b';\nimport '../chain/c';\n",
  'chain/b.ts': "import './d';\n",
  'chain/c.ts': "import '../skipped/late/f';\n",
  'chain/d.ts': "import '../skipped/early/f';\n",
  'skipped/early/package.json': '{"dependencies":null}',
  'skipped/early/f.ts': "import 'pkg';\n",
  'skipped/late/package.json': '{"dependencies":null}',
  'skipped/late/f.ts': "import 'pkg';\n",
});

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

async function cruiserModule(relative: string): Promise<unknown> {
  return import(new URL(relative, CRUISER).href);
}

async function callOf(relative: string, name: string): Promise<Call> {
  const member = fieldOf(await cruiserModule(relative), name);

  if (typeof member !== 'function') {
    throw new TypeError(`dependency-cruiser ${relative} has no ${name}`);
  }

  return (...args) => {
    const result: unknown = Reflect.apply(member, undefined, args);

    return result;
  };
}

function records(value: unknown): Record<string, unknown> {
  return fieldsOf(value);
}

async function cruiserParts(): Promise<CruiserParts & { readonly extract: CruiserExtract }> {
  const extract = await callOf('extract/index.mjs', 'default');
  const gather = await callOf('extract/gather-initial-sources.mjs', 'default');
  const getDependencies = await callOf('extract/extract-dependencies.mjs', 'default');
  const resolve = await callOf('extract/resolve/index.mjs', 'default');
  const clearCaches = await callOf('extract/clear-caches.mjs', 'default');

  return {
    extract: (...inputs) => listOf(extract(...inputs)).slice(),
    gather: (...inputs) => listOf(gather(...inputs)).slice(),
    getDependencies: (...inputs) => listOf(getDependencies(...inputs)).slice(),
    resolve: (...inputs) => records(resolve(...inputs)),
    clearCaches: () => {
      clearCaches();
    },
    environment: process.env,
    plugAndPlay: false,
  };
}

function typeScriptConfig() {
  const fileName = path.join(root, 'tsconfig.json');
  const text: unknown = ts.readConfigFile(fileName, (file) => ts.sys.readFile(file)).config;

  return ts.parseJsonConfigFileContent(text, ts.sys, root, {}, fileName);
}

async function cruiseInputs(extra: Record<string, unknown>) {
  const normalizeOptions = await callOf('main/options/normalize.mjs', 'normalizeCruiseOptions');
  const normalizeResolve = await callOf('main/resolve-options/normalize.mjs', 'default');
  const tsConfig = typeScriptConfig();

  const cruiseOptions = records(
    normalizeOptions(
      {
        baseDir: root,
        preserveSymlinks: true,
        tsPreCompilationDeps: 'specify',
        tsConfig: { fileName: path.join(root, 'tsconfig.json') },
        doNotFollow: { path: DEPENDENCY_PATH },
        enhancedResolveOptions: { extensions: EXTENSIONS },
        ...extra,
      },
      ['src', 'packages'],
    ),
  );

  const resolveOptions = records(await normalizeResolve({}, cruiseOptions, tsConfig));

  return { cruiseOptions, resolveOptions, transpileOptions: { tsConfig, babelConfig: {} } };
}

async function bothWays(extra: Record<string, unknown>) {
  const { extract, ...parts } = await cruiserParts();
  const inputs = await cruiseInputs(extra);

  const run = (call: CruiserExtract) =>
    call(['src', 'packages'], inputs.cruiseOptions, inputs.resolveOptions, inputs.transpileOptions);

  const expected = run(extract);

  const fallback = vi.fn<CruiserExtract>(() => {
    throw new Error('dependency-cruiser assembled the modules');
  });

  const actual = run(withEngineModules(fallback, parts));

  return { expected, actual, fallback, inputs };
}

describe('module assembly on the engine', () => {
  it.skipIf(!hasEngine)('lists the modules dependency-cruiser lists, in its order', async () => {
    const { expected, actual, fallback } = await bothWays({});

    expect(fallback).not.toHaveBeenCalled();
    expect(JSON.stringify(actual)).toBe(JSON.stringify(expected));
  });

  it.skipIf(!hasEngine)(
    'applies exclude, include-only and do-not-follow types the same way',
    async () => {
      const { expected, actual, fallback } = await bothWays({
        exclude: { path: 'lazy', dynamic: true },
        includeOnly: { path: '^(?:src|packages|node_modules)/' },
        doNotFollow: { path: DEPENDENCY_PATH, dependencyTypes: ['npm-dev', 'aliased-workspace'] },
        combinedDependencies: true,
      });

      expect(fallback).not.toHaveBeenCalled();
      expect(JSON.stringify(actual)).toBe(JSON.stringify(expected));
    },
  );

  it.skipIf(!hasEngine)('reports files it cannot read in the order of the walk', async () => {
    const written = vi.spyOn(STDERR_OUTPUT, 'write').mockImplementation(() => true);
    const { extract, ...parts } = await cruiserParts();
    const inputs = await cruiseInputs({});

    const actual = withEngineModules(extract, parts)(
      ['skips'],
      inputs.cruiseOptions,
      inputs.resolveOptions,
      inputs.transpileOptions,
    );

    const files = written.mock.calls.map(([text]) => text.match(/"file":"([^"]+)"/u)?.[1]);
    written.mockRestore();

    expect(actual.map((module) => fieldOf(module, 'source'))).toEqual([
      'skips/a.ts',
      'chain/b.ts',
      'chain/d.ts',
      'skipped/early/f.ts',
      'chain/c.ts',
      'skipped/late/f.ts',
    ]);
    expect(files).toEqual(['skipped/early/f.ts', 'skipped/late/f.ts']);
  });

  it('leaves options it does not cover to dependency-cruiser', async () => {
    const { cruiseOptions, resolveOptions } = await cruiseInputs({});

    expect(assemblesLikeEngine(cruiseOptions, resolveOptions, SWITCHED_ON)).toBe(true);
    expect(
      assemblesLikeEngine({ ...cruiseOptions, maxDepth: 2 }, resolveOptions, SWITCHED_ON),
    ).toBe(false);
    expect(
      assemblesLikeEngine(
        { ...cruiseOptions, tsPreCompilationDeps: true },
        resolveOptions,
        SWITCHED_ON,
      ),
    ).toBe(false);
    expect(
      assemblesLikeEngine(cruiseOptions, { ...resolveOptions, resolveLicenses: true }, SWITCHED_ON),
    ).toBe(false);
    expect(
      assemblesLikeEngine(
        { ...cruiseOptions, exclude: { path: ['a'] } },
        resolveOptions,
        SWITCHED_ON,
      ),
    ).toBe(false);
  });
});

const STUB_OPTIONS = {
  baseDir: '/x',
  moduleSystems: ['es6', 'cjs', 'tsd', 'amd'],
  tsPreCompilationDeps: 'specify',
};

const link = (resolved: string, extra: Record<string, unknown> = {}) => ({
  module: resolved,
  resolved,
  followable: true,
  matchesDoNotFollow: false,
  ...extra,
});

const CORE = link('fs', { followable: false, coreModule: true, dynamic: true });

const TABLE: Record<string, unknown[]> = {
  'a.ts': [link('b.ts'), CORE, 'junk', link('c.ts', { matchesDoNotFollow: true })],
  'b.ts': [link('a.ts'), CORE],
};

const stubEngine = {
  file: vi.fn<EngineHooks['file']>(),
  answer: vi.fn<EngineHooks['answer']>(),
  extract: vi.fn<EngineHooks['extract']>(),
  sources: vi.fn<EngineHooks['sources']>(),
};

const stubParts = (plugAndPlay = false): CruiserParts => ({
  gather: (sources) => listOf(sources).slice(),
  getDependencies: (file) => {
    if (file === 'bad.ts') {
      throw new Error('boom');
    }

    return TABLE[file] ?? [];
  },
  resolve: () => ({ resolved: 'b.ts', followable: true }),
  clearCaches: vi.fn(),
  environment: {},
  plugAndPlay,
});

function stubWalk(sources: string[], options: Record<string, unknown>, fileSystem: unknown = {}) {
  const written = vi.spyOn(STDERR_OUTPUT, 'write').mockImplementation(() => true);
  const run = withEngine(() => ['fallback'], stubParts(), stubEngine);
  const modules = run(sources, { ...STUB_OPTIONS, ...options }, { fileSystem }, {});
  const writes = written.mock.calls.map(([text]) => text);
  written.mockRestore();

  return { modules, writes };
}

const sourcesOf = (modules: readonly unknown[]) => modules.map((item) => fieldOf(item, 'source'));

describe('module walk with stubbed dependency-cruiser parts', () => {
  beforeEach(() => {
    stubEngine.file.mockReset();
    stubEngine.extract.mockReset();
    stubEngine.file.mockReturnValue(undefined);
    stubEngine.extract.mockReturnValue(undefined);
    stubEngine.sources.mockReturnValue(undefined);
  });

  it('walks followed dependencies, adds the ones left out and reports unreadable files', () => {
    const purge = vi.fn();
    const { modules, writes } = stubWalk(
      ['a.ts', 'bad.ts'],
      { exclude: { dynamic: true } },
      { purge },
    );

    expect(purge).toHaveBeenCalledTimes(1);
    expect(modules).toEqual([
      { source: 'a.ts', dependencies: [TABLE['a.ts']?.[0], TABLE['a.ts']?.[3]] },
      {
        source: 'fs',
        followable: false,
        coreModule: true,
        matchesDoNotFollow: false,
        dependencies: [],
      },
      { source: 'b.ts', dependencies: [TABLE['b.ts']?.[0]] },
      { source: 'bad.ts', dependencies: [] },
    ]);
    expect(stubEngine.extract.mock.calls.map(([batch]) => batch.sources)).toEqual([
      ['a.ts', 'bad.ts'],
      ['b.ts'],
    ]);
    expect(writes).toEqual([`${SKIPPED_FILE_MARKER}{"file":"bad.ts","reason":"boom"}\n`]);
  });

  it('keeps every dependency unless exclude names the dynamic ones', () => {
    const plain = stubWalk(['a.ts'], {}, { purge: 1 }).modules;
    const other = stubWalk(['a.ts'], { exclude: { path: 'x' } }, undefined).modules;

    expect(fieldOf(plain[0], 'dependencies')).toEqual(
      TABLE['a.ts']?.filter((item) => item !== 'junk'),
    );
    expect(other).toEqual(plain);
  });

  it('takes dependencies from the engine and falls back when it fails or has nothing', () => {
    const extraction = {
      dependencies: [
        {
          dynamic: false,
          module: './b',
          moduleSystem: 'es6',
          exoticallyRequired: false as const,
          dependencyTypes: [],
        },
      ],
      kept: [{ module: './b', dynamic: false }],
      resolved: new Map<string, string>(),
      missing: new Set<string>(),
    };

    stubEngine.file.mockImplementation((_options, file) => {
      if (file === 'throws.ts') {
        throw new Error('engine failed');
      }

      return file === 'good.ts' ? extraction : undefined;
    });
    stubEngine.sources.mockReturnValue(['good.ts', 'throws.ts']);
    const { modules } = stubWalk(['ignored.ts'], { moduleSystems: ['es6', 'cjs', 'tsd', 'amd'] });

    expect(sourcesOf(modules)).toEqual(['good.ts', 'b.ts', 'fs', 'a.ts', 'throws.ts']);
    expect(fieldOf(modules[0], 'dependencies')).toEqual([
      {
        ...extraction.dependencies[0],
        preCompilationOnly: false,
        resolved: 'b.ts',
        followable: true,
        matchesDoNotFollow: false,
      },
    ]);
  });

  it('walks a listed source once when an earlier source already reached it', () => {
    const { modules } = stubWalk(['b.ts', 'a.ts'], {});

    expect(sourcesOf(modules)).toEqual(['b.ts', 'fs', 'a.ts']);
  });

  it('leaves the walk to dependency-cruiser when it runs under plug and play', () => {
    const extract = vi.fn<CruiserExtract>(() => ['fallback']);
    const run = withEngine(extract, stubParts(true), stubEngine);

    expect(run(['a.ts'], STUB_OPTIONS, {}, {})).toEqual(['fallback']);
  });
});
