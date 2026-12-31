import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, realpathSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { PACKAGE_ROOT } from '../../../../../core/tooling/tool-resolution.mts';
import { fieldOf, listOf } from '../../../../../shared/values/readers.mts';
import { writeFileTree } from '../../test-support/file-tree.mts';
import { type GraphRequest, cliSettings, fields, property } from '../cruiser/cli-steps.mts';
import { cruiseGraph, cruiserCruise } from './cruise-steps.mts';
import { transpileProfile } from '../engine-graph/transpile-profile.mts';
import { call, cruiserAt } from '../cruiser/cruiser-source.mts';
import { withGraphRequestFile } from '../cruiser/cruiser-process.mts';
import { environmentWithoutGit } from '../../../../../shared/test-support/environment/git-free-environment.mts';

const CRUISER_ROOT = path.join(PACKAGE_ROOT, 'node_modules', 'dependency-cruiser');
const cruiser = cruiserAt(CRUISER_ROOT);
const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-graph-steps-')));
const startDirectory = process.cwd();
const checkout = path.join(root, 'checkout');
const HERMETIC = {
  ...environmentWithoutGit(),
  GIT_CONFIG_GLOBAL: '/dev/null',
  GIT_CONFIG_NOSYSTEM: '1',
};
const NO_CALL = 'dependency-cruiser no longer exports a function the graph entry calls';
const WEBPACK_FILE = 'webpack.config.cjs';
const RULES =
  "forbidden: [{ name: 'no-cycles', severity: 'warn', from: {}, to: { circular: true } }]";

function config(options: string): string {
  return `export default {\n${RULES},\noptions: { ${options} },\n};\n`;
}

writeFileTree(root, {
  'package.json': '{"name":"p","type":"module"}\n',
  'tsconfig.json': '{"compilerOptions":{"baseUrl":".","paths":{"@app/*":["src/*"]}}}\n',
  '.babelrc.json': '{}\n',
  [WEBPACK_FILE]: [
    'module.exports = (env, args) => ({',
    "  resolve: { alias: { shown: String(env) + '-' + String(args) } },",
    '});',
  ],
  'src/a.ts': "import { b } from './b';\nexport const a = b;\n",
  'src/b.ts': "import { a } from '@app/a';\nexport const b = 1;\n",
  'test/fixture.ts': "import { a } from '../src/a';\nexport const fixture = a;\n",
  'base.mjs': config("tsConfig: { fileName: 'tsconfig.json' }"),
  'based.mjs': config(`baseDir: ${JSON.stringify(path.join(root, 'src'))}`),
  'babel.mjs': config("babelConfig: { fileName: '.babelrc.json' }"),
  'webpack.mjs': config(
    `webpackConfig: { fileName: '${WEBPACK_FILE}', env: 'prod', arguments: { mode: 'x' } }`,
  ),
  'webpack-plain.mjs': config(`webpackConfig: { fileName: '${WEBPACK_FILE}' }`),
  'collapsed.mjs': config("collapse: '^src/[^/]+'"),
  'filtered.mjs': config("exclude: 'b[.]ts$', includeOnly: '^(?:src|test)/'"),
  'focused.mjs': config("focus: '^src/a', exclude: 'none'"),
  'cached.mjs': config(
    `cache: { folder: ${JSON.stringify(path.join(root, 'cache'))}, strategy: 'content' }`,
  ),
});

beforeAll(() => {
  process.chdir(root);
  writeFileTree(checkout, { 'src/a.ts': 'export const a = 1;\n' });
  execFileSync('git', ['init', '--quiet'], { cwd: checkout, env: HERMETIC, timeout: 10_000 });
  execFileSync('git', ['add', '.'], { cwd: checkout, env: HERMETIC, timeout: 10_000 });
});

afterAll(() => {
  process.chdir(startDirectory);
  rmSync(root, { recursive: true, force: true });
});

function request(file: string, patterns: readonly string[], extra: Partial<GraphRequest> = {}) {
  return { cruiser: CRUISER_ROOT, patterns, config: path.join(root, file), ...extra };
}

async function graphOf(file: string, cruise: typeof cruiserCruise): Promise<unknown> {
  const patterns = ['src', 'test'];
  rmSync(path.join(root, 'cache'), { recursive: true, force: true });
  const settings = await cliSettings(request(file, patterns), cruiser);
  const text = await cruise({ patterns, settings }, cruiser);
  const report: unknown = JSON.parse(text);
  return { modules: fieldOf(report, 'modules'), summary: fieldOf(report, 'summary') };
}

function aliasOf(resolveOptions: unknown): unknown {
  return property(property(resolveOptions, 'alias'), 'shown');
}

describe('graph entry steps', () => {
  it('reads nothing from a missing value and keeps only plain objects as fields', () => {
    const nothing: unknown = JSON.parse('null');

    expect([property(undefined, 'a'), property(nothing, 'a')]).toEqual([undefined, undefined]);
    expect(property({ a: 1 }, 'a')).toBe(1);
    expect([fields([1]), fields('text'), fields({ a: 1 })]).toEqual([{}, {}, { a: 1 }]);
  });

  it('refuses to call something dependency-cruiser no longer exports as a function', () => {
    expect(() => call('text', [])).toThrow(NO_CALL);
    expect(call((left: number, right: number) => left + right, [1, 2])).toBe(3);
  });

  it('loads default and named exports from the dependency-cruiser sources', async () => {
    const named = await cruiser.exported('graph-utl/compare.mjs', 'compareModules');
    const fallback = await cruiser.exported('graph-utl/strip-self-transitions.mjs');

    expect([typeof named, typeof fallback]).toEqual(['function', 'function']);
  });

  it('passes the include and exclude filters and the transpiler configs through', async () => {
    const plain = await cliSettings(request('base.mjs', ['src', 'test/*.ts']), cruiser);
    const filtered = await cliSettings(
      request('base.mjs', ['src'], { includeOnly: '^src', exclude: 'b' }),
      cruiser,
    );

    expect([plain.options['includeOnly'], plain.options['exclude']]).toEqual([
      undefined,
      undefined,
    ]);
    expect([filtered.options['includeOnly'], filtered.options['exclude']]).toEqual(['^src', 'b']);
    expect(property(plain.transpileOptions.tsConfig, 'options') === undefined).toBe(false);
    expect([plain.transpileOptions.babelConfig, plain.resolveOptions]).toEqual([{}, {}]);
    expect((await cliSettings(request('babel.mjs', ['src']), cruiser)).transpileOptions).toEqual({
      tsConfig: {},
      babelConfig: {},
    });
  });

  it('reads the webpack resolve options with and without an environment', async () => {
    const withEnvironment = await cliSettings(request('webpack.mjs', ['src']), cruiser);
    const plain = await cliSettings(request('webpack-plain.mjs', ['src']), cruiser);

    expect(aliasOf(withEnvironment.resolveOptions)).toBe('prod-[object Object]');
    expect(aliasOf(plain.resolveOptions)).toBe('null-null');
  });

  it('checks inputs against the base directory and fails on one that does not exist', async () => {
    const based = await cliSettings(request('based.mjs', ['a.ts']), cruiser);

    expect(property(property(based.options['ruleSet'], 'options'), 'baseDir')).toBe(
      path.join(root, 'src'),
    );
    await expect(cliSettings(request('base.mjs', ['missing']), cruiser)).rejects.toThrow(
      "Can't open 'missing' for reading. Does it exist?\n",
    );
  });

  it.each(['base.mjs', 'collapsed.mjs', 'filtered.mjs', 'focused.mjs', 'cached.mjs'])(
    'makes the same graph as the cruise of dependency-cruiser for %s',
    async (file) => {
      const own = await graphOf(file, cruiseGraph);
      const cruised = await graphOf(file, cruiserCruise);

      expect(own).toEqual(cruised);
    },
  );

  it.each([
    [['src'], ['src/a.ts', 'src/b.ts']],
    [[], []],
  ])('cruises %o with options that carry no rule set', async (patterns, sources) => {
    const settings = {
      options: { outputType: 'json', baseDir: root },
      resolveOptions: {},
      transpileOptions: { tsConfig: {}, babelConfig: {} },
    };
    const own: unknown = JSON.parse(await cruiseGraph({ patterns, settings }, cruiser));

    expect(listOf(fieldOf(own, 'modules')).map((item) => fieldOf(item, 'source'))).toEqual(sources);
  });

  it('hands the entry a tree seed only for a project in a git checkout', async () => {
    const seedOf = (projectRoot: string) =>
      withGraphRequestFile(
        { ...request('base.mjs', ['src']), projectRoot },
        async (requestFile) => {
          const sent: unknown = JSON.parse(readFileSync(requestFile, 'utf8'));
          const seed = fieldOf(sent, 'treeSeed');
          return typeof seed === 'string' ? readFileSync(seed, 'utf8').length > 0 : seed;
        },
      );

    expect([await seedOf(checkout), await seedOf(root)]).toEqual([true, undefined]);
  });
});

describe('transpileProfile', () => {
  const profile = (options: Readonly<Record<string, unknown>>): string | undefined =>
    transpileProfile({ tsConfig: { options: { module: 99, ...options } } });

  it('tells the engine when a decorator can change what a file imports', () => {
    expect(profile({ experimentalDecorators: true })).toBe('mts-fields,lowered');
    expect(profile({ emitDecoratorMetadata: true })).toBe('mts-fields,legacy-decorators');
    const emitting = { experimentalDecorators: true, emitDecoratorMetadata: true };
    expect(profile(emitting)).toBe('mts-fields,lowered,metadata');
    expect(profile({ ...emitting, strict: true })).toBe('mts-fields,lowered,metadata,strict-nulls');
    expect(profile({ ...emitting, strictNullChecks: false })).toBe(
      'mts-fields,lowered,metadata,loose-nulls',
    );
    expect(profile({ ...emitting, target: 99 })).toBe('fields,lowered,metadata');
    expect(profile({ ...emitting, importHelpers: true })).toBeUndefined();
    expect(profile({ experimentalDecorators: false })).toBe('mts-fields');
    expect(profile({ experimentalDecorators: true, preserveValueImports: true })).toBeUndefined();
  });
});
