import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, realpathSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import { PACKAGE_ROOT } from '../../../../../core/tooling/tool-resolution.mts';
import { runTypecheck } from '../../static-checks/typescript.mts';
import { resolveTool } from '../../typed/tooling.mts';

const roots: string[] = [];
const source =
  "export const mode = process.env['NODE_ENV'];\n" +
  'export function identity(value) { return value; }\n';
const configOptions = {
  target: 'ES2022',
  module: 'ESNext',
  moduleResolution: 'Bundler',
  lib: ['ES2022'],
  types: [],
  noEmit: true,
  strict: false,
  skipLibCheck: true,
};

afterEach(() => {
  vi.unstubAllEnvs();
});

afterAll(() => {
  for (const root of roots.splice(0)) rmSync(root, { recursive: true, force: true });
});

function project(configFiles: Readonly<Record<string, string>>): string {
  const directory = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-diff-')));
  roots.push(directory);
  const root = path.join(directory, 'head');
  mkdirSync(root);
  const files = {
    ...configFiles,
    'src/main.ts': source,
    'benchmarks/setup.ts': "import '../support/context.js';\n",
    'support/context.d.ts': '/// <reference types="node" />\nexport {};\n',
  };
  for (const [name, text] of Object.entries(files)) {
    const file = path.join(root, name);
    mkdirSync(path.dirname(file), { recursive: true });
    writeFileSync(file, text);
  }
  symlinkSync(path.join(PACKAGE_ROOT, 'node_modules'), path.join(root, 'node_modules'), 'dir');
  return root;
}

async function findings(root: string, engine: string, exclude: readonly string[] = []) {
  const policy = path.join(root, 'policy.json');
  writeFileSync(policy, JSON.stringify({ exclude, tools: { typescript: { engine } } }));
  vi.stubEnv('NITPICKER_POLICY', policy);
  return runTypecheck({
    analyzerName: 'typescript-typecheck',
    kind: 'typecheck',
    projectRoot: root,
    policyRoot: PACKAGE_ROOT,
    toolRoot: PACKAGE_ROOT,
    liveProjectRoot: PACKAGE_ROOT,
    configRelativePath: 'languages/typescript/preset/defaults/tsconfig.quality.json',
    ignoreRelativePath: undefined,
    includeOnly: undefined,
    exclude: undefined,
    patterns: [],
    environment: { NITPICKER_POLICY: policy },
  });
}

const projectConfigs = [
  [
    'include roots',
    {
      'tsconfig.json': JSON.stringify({
        compilerOptions: configOptions,
        include: ['src', 'benchmarks'],
      }),
    },
  ],
  [
    'explicit files',
    {
      'tsconfig.json': JSON.stringify({
        compilerOptions: configOptions,
        files: ['src/main.ts', 'benchmarks/setup.ts'],
      }),
    },
  ],
  [
    'inherited include roots relative to the base config',
    {
      'tsconfig.json': JSON.stringify({ extends: './config/base.json' }),
      'config/base.json': JSON.stringify({
        compilerOptions: configOptions,
        include: ['../src', '../benchmarks'],
      }),
    },
  ],
] satisfies readonly (readonly [string, Readonly<Record<string, string>>])[];

const cases = projectConfigs.flatMap(([name, configs]) =>
  ['native', 'project'].map((engine) => ({ name, configs, engine })),
);

type PreparedFixture = {
  readonly root: string;
  readonly baseline: {
    readonly status: number | null;
    readonly stdout: string;
    readonly stderr: string;
  };
};

const prepared = new Map<string, PreparedFixture>();

beforeAll(() => {
  const compiler = path.join(
    resolveTool('typescript', { projectRoot: PACKAGE_ROOT }).root,
    'lib/tsc.js',
  );
  for (const [name, configs] of projectConfigs) {
    const root = project(configs);
    const { status, stdout, stderr } = spawnSync(
      process.execPath,
      [compiler, '--noEmit', '-p', root],
      {
        encoding: 'utf8',
        timeout: 20_000,
      },
    );
    prepared.set(name, { root, baseline: { status, stdout, stderr } });
  }
});

function preparedFixture(name: string): PreparedFixture {
  const fixture = prepared.get(name);
  if (fixture === undefined) {
    throw new Error('Missing type-check fixture');
  }
  return fixture;
}

describe('the type check preserves the project global type context', () => {
  it.each(cases)(
    'loads transitive Node globals from $name with $engine',
    async ({ name, engine }) => {
      const { root, baseline } = preparedFixture(name);
      expect(baseline).toEqual({ status: 0, stdout: '', stderr: '' });

      const result = await findings(root, engine);
      expect(result.map(({ path: file, rule }) => ({ path: file, rule }))).toEqual([
        { path: 'src/main.ts', rule: 'TS7006' },
      ]);
    },
  );

  it.each(['native', 'project'])(
    'retains supplemental and excluded roots for globals without their diagnostics with %s',
    async (engine) => {
      const root = project({
        'tsconfig.json': JSON.stringify({
          compilerOptions: configOptions,
          include: ['src', 'benchmarks/setup.ts'],
        }),
      });
      writeFileSync(
        path.join(root, 'benchmarks/setup.ts'),
        "import '../support/context.js';\nimport './helper.js';\nexport const invalid: number = 'text';\n",
      );
      writeFileSync(
        path.join(root, 'benchmarks/helper.ts'),
        "export const invalid: number = 'text';\n",
      );
      writeFileSync(path.join(root, 'src/excluded.ts'), 'export const missing = process.pid;\n');

      const result = await findings(root, engine, ['src/excluded.ts']);
      expect(result.map(({ path: file, rule }) => ({ path: file, rule }))).toEqual([
        { path: 'src/main.ts', rule: 'TS7006' },
      ]);
    },
  );
});

describe('context-only files under a symlinked project root', () => {
  it('reads the compiler real paths as files of the project', async () => {
    const { contextOnlyOf } = await import('./context-only-files.mts');
    const base = realpathSync(mkdtempSync(path.join(tmpdir(), 'context-only-link-')));
    const real = path.join(base, 'real');
    mkdirSync(real);
    const linked = path.join(base, 'linked');
    symlinkSync(real, linked, 'dir');
    try {
      const found = contextOnlyOf(linked, {
        complete: [path.join(real, 'src/a.ts'), path.join(real, 'web/b.ts')],
        scoped: [path.join(real, 'src/a.ts')],
      });
      expect([...found]).toStrictEqual(['web/b.ts']);
    } finally {
      rmSync(base, { recursive: true, force: true });
    }
  });
});

describe('context-only files of a config nitpicker cannot read', () => {
  it.each([
    ['is not JSON', '{ // a comment\n}'],
    ['is not an object', '[1]'],
    ['is null', 'null'],
  ])('finds none when the config %s', async (_, text) => {
    const { contextOnlyFiles, contextRoots } = await import('./context-only-files.mts');
    const { readLayout } = await import('../../typed/head-policy.mts');
    const ts = (await import('typescript')).default;
    const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'context-only-config-')));
    roots.push(root);
    const configPath = path.join(root, 'tsconfig.json');
    writeFileSync(configPath, text);

    expect(contextRoots(configPath, root, readLayout())).toBeUndefined();
    expect(contextOnlyFiles(configPath, root, { layout: readLayout(), ts })).toEqual(new Set());
  });
});
