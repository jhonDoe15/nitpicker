import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { fieldOf, isPlainObject } from '../../../../../shared/values/readers.mts';
import { ENGINE_SWITCH, engineExtraction } from './engine-dependencies.mts';
import { bareLookupLikeEngine, bareNamesFor } from './bare-names.mts';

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
