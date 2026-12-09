import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it, vi } from 'vitest';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { fieldOf, isPlainObject } from '../../../../../shared/values/readers.mts';
import { ENGINE_SWITCH, engineExtraction } from './engine-dependencies.mts';
import { bareLookupLikeEngine, bareNamesFor, resolvesPlainFiles } from './bare-names.mts';

const hasEngine = findEngine(process.env) !== undefined;
const POLICY_TSCONFIG = path.resolve(
  import.meta.dirname,
  '../../../preset/defaults/tsconfig.quality.json',
);
const CRUISER = new URL('../', import.meta.resolve('dependency-cruiser'));
const NAMES = ['./b', './c', './d', './e.js', './f.json', '../up/g', './h', './i', './missing'];
const ANSWERED = ['./b', './c', './d', './f.json', '../up/g', './h', './i'];
const BARE = [
  'pkg',
  'pkg/sub',
  '@scope/lib',
  '@scope/lib/deep/file',
  'typed',
  'single',
  'mapped/one',
  'mapped/two',
  'mapped/gone',
  'local',
  'chained',
  'absent',
];
const BARE_ANSWERED = BARE.filter((name) => name !== 'absent');

const FILES: Readonly<Record<string, string>> = {
  'src/a.ts': `${NAMES.map((name) => `import '${name}';`).join('\n')}\n`,
  'src/b.ts': '',
  'src/b.js': '',
  'src/c/index.tsx': '',
  'src/d/package.json': '{"main":"./lib.js"}',
  'src/d/lib.js': '',
  'src/e.ts': '',
  'src/f.json': '{}',
  'up/g.ts': '',
  'src/h': '',
  'src/h.ts': '',
  'src/i.ts': '',
  'src/i/index.ts': '',
  'src/bare.ts': `${BARE.map((name) => `import '${name}';`).join('\n')}\n`,
  'local.ts': '',
  'src/mapped/one.tsx': '',
  'src/mapped/two/index.ts': '',
  'tsconfig.plain.json': '{"compilerOptions":{}}',
  'tsconfig.paths.json': JSON.stringify({
    compilerOptions: {
      baseUrl: '.',
      paths: { 'mapped/*': ['src/mapped/*'] },
      types: [],
      lib: ['ES2022'],
    },
  }),
  'node_modules/pkg/package.json': '{"main":"dist/entry"}',
  'node_modules/pkg/dist/entry.js': '',
  'node_modules/pkg/sub/index.js': '',
  'node_modules/@scope/lib/index.mjs': '',
  'node_modules/@scope/lib/index.js': '',
  'node_modules/@scope/lib/deep/file.ts': '',
  'node_modules/@types/typed/index.d.ts': '',
  'node_modules/@types/typed/index.ts': '',
  'node_modules/single.js': '',
  'node_modules/mapped/gone.js': '',
  'node_modules/chained/package.json': '{"main":"./next"}',
  'node_modules/chained/next/package.json': '{"main":"start.js"}',
  'node_modules/chained/next/start.js': '',
};

const folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-engine-resolve-'));
for (const [file, text] of Object.entries(FILES)) {
  mkdirSync(path.dirname(path.join(folder, file)), { recursive: true });
  writeFileSync(path.join(folder, file), text);
}

afterAll(() => {
  rmSync(folder, { recursive: true, force: true });
});

type Call = (...args: unknown[]) => unknown;

function callable(value: unknown): value is Call {
  return typeof value === 'function';
}

function callOf(module: unknown, name: string): Call {
  const member = fieldOf(module, name);
  if (!callable(member)) {
    throw new Error(`dependency-cruiser has no ${name} function`);
  }
  return member;
}

async function resolveOptions(
  extensions: readonly string[],
  tsConfig: string,
  baseUrl?: string,
): Promise<Record<string, unknown>> {
  const normalize = callOf(
    await import(new URL('main/resolve-options/normalize.mjs', CRUISER).href),
    'default',
  );
  const options: unknown = await normalize(
    {},
    {
      preserveSymlinks: true,
      tsConfig: { fileName: tsConfig },
      enhancedResolveOptions: { extensions },
    },
    baseUrl === undefined ? {} : { options: { baseUrl } },
  );
  return isPlainObject(options) ? { ...options } : {};
}

async function cruiserResolve(options: Record<string, unknown>, name: string): Promise<string> {
  const resolve = callOf(
    await import(new URL('extract/resolve/resolve.mjs', CRUISER).href),
    'resolve',
  );
  return String(resolve(name, path.join(folder, 'src'), options, `test-${name}`));
}

describe('relative name resolution on the engine', () => {
  it.skipIf(!hasEngine)(
    'answers the names it can and each answer is what enhanced-resolve finds',
    async () => {
      const extensions = ['.ts', '.tsx', '.js', '.json'];
      const options = await resolveOptions(extensions, POLICY_TSCONFIG);
      const answers = engineExtraction(
        { baseDirectory: folder, files: ['src/a.ts'], extensions },
        { ...process.env, [ENGINE_SWITCH]: 'required' },
      ).get('src/a.ts');

      expect([...(answers?.resolved.keys() ?? [])].sort()).toEqual([...ANSWERED].sort());
      expect([...(answers?.missing ?? [])].sort()).toEqual(['./e.js', './missing']);
      await expect(cruiserResolve(options, './e.js')).rejects.toThrow(/Can't resolve '\.\/e\.js'/u);
      await expect(cruiserResolve(options, './missing')).rejects.toThrow(
        /Can't resolve '\.\/missing'/u,
      );
      const matches = await Promise.all(
        ANSWERED.map(async (name) => [name, await cruiserResolve(options, name)] as const),
      );
      expect(answers?.resolved).toEqual(new Map(matches));
    },
  );
});

describe('bare name resolution on the engine', () => {
  it.skipIf(!hasEngine)(
    'answers package and mapped names exactly as enhanced-resolve with the tsconfig plugin',
    async () => {
      const extensions = ['.ts', '.tsx', '.js', '.json'];
      const tsConfig = path.join(folder, 'tsconfig.paths.json');
      const bare = bareNamesFor({ tsConfig: { fileName: tsConfig } });
      const answers = engineExtraction(
        { baseDirectory: folder, files: ['src/bare.ts'], extensions, paths: bare?.entries ?? [] },
        { ...process.env, [ENGINE_SWITCH]: 'required' },
      ).get('src/bare.ts');
      const options = await resolveOptions(extensions, tsConfig, folder);

      expect(bareLookupLikeEngine(options, bare)).toBe(true);
      expect([...(answers?.resolved.keys() ?? [])].sort()).toEqual([...BARE_ANSWERED].sort());
      expect([...(answers?.missing ?? [])]).toEqual(['absent']);
      await expect(cruiserResolve(options, 'absent')).rejects.toThrow(/Can't resolve 'absent'/u);
      const matches = await Promise.all(
        BARE_ANSWERED.map(async (name) => [name, await cruiserResolve(options, name)] as const),
      );
      expect(answers?.resolved).toEqual(new Map(matches));
    },
  );

  it('refuses a resolver whose plugin reads another base', async () => {
    const tsConfig = path.join(folder, 'tsconfig.paths.json');
    const bare = bareNamesFor({ tsConfig: { fileName: tsConfig } });
    const options = await resolveOptions(['.ts'], tsConfig);

    expect(bareLookupLikeEngine({ ...options, modules: ['node_modules'] }, bare)).toBe(false);
    expect(bareLookupLikeEngine(options, bare && { ...bare, baseUrl: '/elsewhere' })).toBe(false);
  });
});

class TsconfigPathsPlugin {
  absoluteBaseUrl = '/base';
  extensions = ['.ts'];
  referenceMatchMap = {};
}

const LIKE_ENGINE = {
  modules: ['node_modules', 'node_modules/@types'],
  exportsFields: [],
  tsconfig: false,
  extensions: ['.ts'],
  plugins: [new TsconfigPathsPlugin()],
  tsConfig: 'tsconfig.json',
};
const NAMES_OF_BASE = { configFile: 'tsconfig.json', baseUrl: '/base', entries: [] };

describe('the tsconfig path mapping', () => {
  it('maps nothing when the engine got no tsconfig', () => {
    expect(bareNamesFor({})).toEqual({ configFile: undefined, baseUrl: undefined, entries: [] });
  });

  it('is unknown when the tsconfig does not load', () => {
    expect(bareNamesFor({ tsConfig: { fileName: folder } })).toBeUndefined();
  });

  it('reports a tsconfig-paths module that lacks the function it needs', async () => {
    vi.resetModules();
    vi.doMock('node:module', async (original) => ({
      ...(await original<Record<string, unknown>>()),
      createRequire: () => Object.assign(() => ({}), { resolve: () => '/none' }),
    }));
    const mocked = await import('./bare-names.mts');
    vi.doUnmock('node:module');

    expect(() => mocked.bareNamesFor({ tsConfig: { fileName: 'tsconfig.json' } })).toThrow(
      'tsconfig-paths has no loadConfig function',
    );
  });

  it('reads the tsconfig of the rule set when the options have none', () => {
    const names = bareNamesFor({
      ruleSet: { options: { tsConfig: { fileName: POLICY_TSCONFIG } } },
    });

    expect(names?.configFile).toBe(POLICY_TSCONFIG);
  });

  it('falls back to the working folder for a tsconfig without a base or paths', () => {
    const configFile = path.join(folder, 'tsconfig.plain.json');

    expect(bareNamesFor({ tsConfig: { fileName: configFile } })).toEqual({
      configFile,
      baseUrl: path.resolve('./'),
      entries: [{ pattern: '*', paths: [path.resolve('./', '*')] }],
    });
  });
});

describe('a resolver that looks bare names up like the engine', () => {
  it('accepts a resolver with no unusual options', () => {
    expect(bareLookupLikeEngine(LIKE_ENGINE, NAMES_OF_BASE)).toBe(true);
    expect(bareLookupLikeEngine({ ...LIKE_ENGINE, tsconfig: undefined }, NAMES_OF_BASE)).toBe(true);
  });

  it('refuses when the engine has no names or the options differ', () => {
    expect(bareLookupLikeEngine(LIKE_ENGINE, undefined)).toBe(false);
    expect(bareLookupLikeEngine({ ...LIKE_ENGINE, tsconfig: 'x' }, NAMES_OF_BASE)).toBe(false);
    expect(bareLookupLikeEngine({ ...LIKE_ENGINE, preferRelative: true }, NAMES_OF_BASE)).toBe(
      false,
    );
    expect(bareLookupLikeEngine({ ...LIKE_ENGINE, roots: ['/r'] }, NAMES_OF_BASE)).toBe(false);
  });

  it('refuses a plugin that differs from the one the engine mirrors', () => {
    const plugin = new TsconfigPathsPlugin();
    const plugins = (changed: Partial<TsconfigPathsPlugin>) => [Object.assign(plugin, changed)];

    expect(bareLookupLikeEngine({ ...LIKE_ENGINE, plugins: [{}] }, NAMES_OF_BASE)).toBe(false);
    expect(bareLookupLikeEngine({ ...LIKE_ENGINE, extensions: ['.js'] }, NAMES_OF_BASE)).toBe(
      false,
    );
    expect(
      bareLookupLikeEngine(
        { ...LIKE_ENGINE, plugins: plugins({ referenceMatchMap: { a: 1 } }) },
        NAMES_OF_BASE,
      ),
    ).toBe(false);
  });

  it('expects no plugin when the engine had no tsconfig', () => {
    const names = { configFile: undefined, baseUrl: undefined, entries: [] };

    expect(bareLookupLikeEngine({ ...LIKE_ENGINE, plugins: [] }, names)).toBe(true);
    expect(bareLookupLikeEngine(LIKE_ENGINE, names)).toBe(false);
  });
});

describe('a resolver that finds plain files', () => {
  it('accepts default options and only the tsconfig paths plugin', () => {
    expect(resolvesPlainFiles({})).toBe(true);
    expect(
      resolvesPlainFiles({
        mainFiles: ['index'],
        tsconfig: false,
        plugins: [new TsconfigPathsPlugin()],
      }),
    ).toBe(true);
  });

  it('refuses extra resolution features', () => {
    expect(resolvesPlainFiles({ alias: { a: 'b' } })).toBe(false);
    expect(resolvesPlainFiles({ mainFiles: ['main'] })).toBe(false);
    expect(resolvesPlainFiles({ tsconfig: true })).toBe(false);
    expect(resolvesPlainFiles({ fullySpecified: true })).toBe(false);
    expect(resolvesPlainFiles({ plugins: [{}] })).toBe(false);
  });
});
