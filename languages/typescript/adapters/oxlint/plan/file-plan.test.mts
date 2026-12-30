import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, afterEach, describe, expect, it, vi } from 'vitest';
import { RUN_ALONE_STATUS } from '../../../../../shared/processes/run-hosts/run-host-client.mts';
import { FRESH_MODULES_VARIABLE } from '../../../../../shared/processes/run-hosts/fresh-modules.mts';
import { fieldsOf, parseJson } from '../../../../../shared/values/readers.mts';
import { filePlan, hostedRun } from '../oxlint-plan.mts';
import { SharedResolverRefused, type configResolver } from './configs/config-resolver.mts';
import { readLayout } from '../../../preset/head-policy.mts';
import type { listNativeRules } from './rule-listing.mts';

const PINNED_LIB = { types: [], lib: ['ES2022'] };
const METADATA_RULE = '@typescript-eslint/consistent-type-imports';

const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-oxlint-plan-'));
mkdirSync(path.join(root, 'src'));
const SOURCES: Readonly<Record<string, string | Buffer>> = {
  'src/a.ts': Buffer.from('\uFEFF@Injectable()\nexport class A {}\n', 'utf16le'),
  'src/b.ts': 'export const b = 1;\n',
  'src/c.ts': '@Injectable()\nexport class C {}\n',
  'src/d.ts': '@Injectable()\nexport class D {}\n',
  'src/e.ts': 'export const e = 1;\n',
  'src/f.ts': 'export const f = 1;\n',
  'src/g.ts': 'export const g = 1;\n',
  'src/i.ts': '@Broken(\nexport class I {}\n',
  'src/h.ts': '/**\n * @param value\n */\nexport const h = (value: string) => value;\n',
  'tsconfig.json': JSON.stringify({
    compilerOptions: { ...PINNED_LIB, experimentalDecorators: true, emitDecoratorMetadata: true },
  }),
  'tsconfig.plain.json': JSON.stringify({
    compilerOptions: { ...PINNED_LIB, experimentalDecorators: true },
  }),
};
for (const [file, text] of Object.entries(SOURCES)) {
  writeFileSync(path.join(root, file), text);
}

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

const decorated = {
  rules: {
    [METADATA_RULE]: 'error',
    'typed/checked': ['warn', { strict: true }],
    'quiet-rule': 'off',
    'typed/quiet': ['off'],
    'core-rule': 2,
  },
  plugins: {
    typed: {
      rules: {
        checked: { meta: { docs: { requiresTypeChecking: true }, messages: { found: 'Found' } } },
      },
    },
    '@': { rules: { 'core-rule': { meta: { messages: { core: 'Core' } } } } },
  },
  languageOptions: {
    parserOptions: { project: true, tsconfigRootDir: root },
    globals: { zeta: true, alpha: 'off', beta: 'readonly', gamma: 'writeable', delta: 'writable' },
  },
  linterOptions: { noInlineConfig: true },
  settings: { react: { version: '19' } },
};

const plainProject = {
  rules: { [METADATA_RULE]: 'error' },
  languageOptions: {
    parserOptions: { project: ['tsconfig.plain.json', 3], tsconfigRootDir: root },
  },
};

const noRoot = {
  rules: { [METADATA_RULE]: 'error' },
  languageOptions: { parserOptions: { project: true } },
};

const CONFIGS: Readonly<Record<string, unknown>> = {
  'src/a.ts': decorated,
  'src/b.ts': decorated,
  'src/c.ts': plainProject,
  'src/d.ts': noRoot,
  'src/e.ts': null,
  'src/f.ts': 'not a config',
  'src/g.ts': undefined,
  'src/h.ts': decorated,
  'src/i.ts': decorated,
};

function configOf(file: string): Promise<unknown> {
  return Promise.resolve(CONFIGS[file]);
}

describe('planning oxlint groups from the ESLint configs', () => {
  it('groups files by their enabled rules and drops decorator metadata rules on decorated files', async () => {
    const plan = await filePlan({ root, patterns: ['src/*.ts'] }, () => Promise.resolve(configOf));
    const empty = { rules: {}, globals: {}, settings: {} };

    expect(plan.groups).toEqual([
      {
        files: ['src/a.ts', 'src/i.ts'],
        rules: {
          'core-rule': 2,
          'typed/checked': ['warn', { strict: true }],
        },
        globals: {
          alpha: 'off',
          beta: 'readonly',
          delta: 'writable',
          gamma: 'writable',
          zeta: 'writable',
        },
        settings: { react: { version: '19' } },
      },
      {
        files: ['src/b.ts', 'src/h.ts'],
        rules: {
          [METADATA_RULE]: 'error',
          'core-rule': 2,
          'typed/checked': ['warn', { strict: true }],
        },
        globals: {
          alpha: 'off',
          beta: 'readonly',
          delta: 'writable',
          gamma: 'writable',
          zeta: 'writable',
        },
        settings: { react: { version: '19' } },
      },
      {
        files: ['src/c.ts', 'src/d.ts'],
        rules: { [METADATA_RULE]: 'error' },
        globals: {},
        settings: {},
      },
      { files: ['src/e.ts', 'src/f.ts'], ...empty },
    ]);
    expect(plan.noInlineConfig).toEqual(['src/a.ts', 'src/b.ts', 'src/h.ts', 'src/i.ts']);
    expect(plan.typedPluginRules).toEqual(['typed/checked']);
    expect(plan.ruleMessages).toEqual({
      [METADATA_RULE]: {},
      'core-rule': { core: 'Core' },
      'typed/checked': { found: 'Found' },
    });
  });

  it('reads each tsconfig once for configs that share it', async () => {
    const configs: Readonly<Record<string, unknown>> = {
      'src/a.ts': { ...decorated },
      'src/b.ts': { ...decorated },
    };
    const plan = await filePlan({ root, patterns: ['src/[ab].ts'] }, () =>
      Promise.resolve((file) => Promise.resolve(configs[file])),
    );

    expect(plan.groups.map((group) => group.files)).toEqual([['src/a.ts'], ['src/b.ts']]);
  });

  it.each([
    ["nitpicker's own typed rule", 'nitpicker/typed', true, [2]],
    ["nitpicker's own rule without types", 'nitpicker/plain', false, []],
    ['a typed rule of another plugin', 'other/typed', true, []],
  ])('says whether the engine is asked about types: %s', async (_, ruleId, typed, told) => {
    const [plugin = '', rule = ''] = ruleId.split('/');
    const meta = { docs: { requiresTypeChecking: typed } };
    const config = {
      rules: { [ruleId]: 'error' },
      plugins: { [plugin]: { rules: { [rule]: { meta } } } },
    };
    const counts: number[] = [];
    await filePlan(
      { root, patterns: ['src/[bh].ts'], onTypes: (count) => counts.push(count()) },
      () => Promise.resolve(() => Promise.resolve(config)),
    );

    expect(counts).toEqual(told);
  });

  it('resolves no config when no file matches', async () => {
    const plan = await filePlan({ root, patterns: ['missing/*.ts'] }, () => {
      throw new Error('no file needs a config');
    });

    expect(plan.groups).toEqual([]);
  });
});

type Written = { readonly stdout: string[]; readonly stderr: string[] };

type Seams = {
  readonly nativeRules: typeof listNativeRules;
  readonly resolver: typeof configResolver;
};

const noConfig: typeof configResolver = () => Promise.resolve(() => Promise.resolve(undefined));

function native(rules: readonly string[]): typeof listNativeRules {
  return () => Promise.resolve([...rules]);
}

function sinks(seams: Partial<Seams> = {}): {
  written: Written;
  output: Parameters<typeof hostedRun>[1];
} {
  const written: Written = { stdout: [], stderr: [] };
  return {
    written,
    output: {
      resolver: noConfig,
      nativeRules: native([]),
      ...seams,
      stdout: { write: (text) => written.stdout.push(text) },
      stderr: { write: (text) => written.stderr.push(text) },
    },
  };
}

describe('planning as a program', () => {
  const originalExitCode = process.exitCode;
  const originalArguments = process.argv;

  afterEach(() => {
    process.exitCode = originalExitCode;
    process.argv = originalArguments;
    Reflect.deleteProperty(process.env, FRESH_MODULES_VARIABLE);
  });

  it('prints the plan with the native rules and exits with zero', async () => {
    const { written, output } = sinks({ nativeRules: native(['no-debugger']) });

    await expect(hostedRun([root, 'src/*.ts'], output)).resolves.toBe(0);

    expect(written.stderr).toEqual([]);
    expect(parseJson(written.stdout.join(''))).toEqual({
      typedFiles: 0,
      endToEndRoot: 'e2e',
      groups: [],
      noInlineConfig: [],
      typedPluginRules: [],
      ruleMessages: {},
      nativeRules: ['no-debugger'],
    });
    expect(process.env[FRESH_MODULES_VARIABLE]).toMatch(/^[\da-f-]{36}$/u);
  });

  it('leaves the end-to-end root out of the plan when the layout has no end-to-end tests', async () => {
    const layout = readLayout();
    const { written, output } = sinks();

    await hostedRun([root, 'src/*.ts'], {
      ...output,
      layout: () => ({ ...layout, isEndToEndTest: () => false }),
    });

    expect(Object.keys(fieldsOf(parseJson(written.stdout.join(''))))).toEqual([
      'typedFiles',
      'groups',
      'noInlineConfig',
      'typedPluginRules',
      'ruleMessages',
      'nativeRules',
    ]);
  });

  it('asks to be run alone when the configuration cannot be read in a shared process', async () => {
    const { written, output } = sinks({
      resolver: () => Promise.reject(new SharedResolverRefused('cached')),
    });

    await expect(hostedRun([root, 'src/*.ts'], output)).resolves.toBe(RUN_ALONE_STATUS);

    expect(written).toEqual({ stdout: [], stderr: [] });
  });

  it.each([
    ['an error', new Error('policy did not load'), 'policy did not load'],
    ['a value that is not an error', 'plain text', 'plain text'],
    [
      'an error without a stack',
      Object.assign(new Error('no stack'), { stack: undefined }),
      'no stack',
    ],
  ])('reports %s that fails the planning', async (_, failure, text) => {
    const { written, output } = sinks({
      nativeRules: vi.fn().mockRejectedValue(failure),
    });

    await expect(hostedRun([root, 'src/*.ts'], output)).resolves.toBe(2);

    expect(written).toEqual({ stdout: [], stderr: [`oxlint planning failed: ${text}\n`] });
  });
});
