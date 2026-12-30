import { readdirSync, readFileSync, rmSync } from 'node:fs';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { createProject, lintProject, TYPED_POLICY } from '../test-support/oxlint-project.mts';
import { fieldOf, parseJson } from '../../../../../shared/values/readers.mts';
import { createStage, hideNestedTypeScriptConfigs } from './oxlint-stage.mts';

const PINNED_OPTIONS = { types: [], lib: ['ES2022'] };
const CONSUMER = [
  'declare const value: string | null;',
  'export const needed = value as string;',
  'export const redundant = value as string | null;',
  '',
].join('\n');

function lintConfig(types: readonly string[] = []) {
  return JSON.stringify({
    extends: './tsconfig.json',
    compilerOptions: { allowJs: true, noEmit: true, skipLibCheck: true, lib: ['ES2022'], types },
    include: ['src/**/*.ts', 'gen/**/*.ts'],
  });
}

const PROJECTS = [
  {
    name: 'a content mapper in an extended config',
    files: {
      'configs/base.json': JSON.stringify({
        contentMappers: [{ package: 'mapper', extensions: ['.astro'] }],
      }),
      'tsconfig.json': JSON.stringify({
        extends: './configs/base.json',
        compilerOptions: PINNED_OPTIONS,
      }),
    },
  },
  {
    name: 'isolatedDeclarations next to the lint allowJs',
    files: {
      'tsconfig.json': JSON.stringify({
        compilerOptions: { ...PINNED_OPTIONS, declaration: true, isolatedDeclarations: true },
      }),
    },
  },
  {
    name: 'a relative rootDir in an extended config',
    files: {
      'configs/base.json': JSON.stringify({
        compilerOptions: { ...PINNED_OPTIONS, rootDir: '..' },
      }),
      'tsconfig.json': JSON.stringify({
        extends: './configs/base.json',
        compilerOptions: PINNED_OPTIONS,
      }),
    },
  },
  {
    name: 'a relative rootDir below the project root',
    files: {
      'tsconfig.json': JSON.stringify({ compilerOptions: { ...PINNED_OPTIONS, rootDir: './src' } }),
    },
  },
  {
    name: 'rootDirs that merge a generated folder into src',
    files: {
      'tsconfig.json': JSON.stringify({
        compilerOptions: { ...PINNED_OPTIONS, composite: true, rootDirs: ['./src', './gen'] },
      }),
      'gen/value.ts': 'export declare const value: string | null;\n',
      'src/consumer.ts': [
        "import { value } from './value';",
        ...CONSUMER.split('\n').slice(1),
      ].join('\n'),
    },
  },
  {
    name: 'type definitions that are not installed',
    types: ['missing'],
    files: { 'tsconfig.json': JSON.stringify({ compilerOptions: PINNED_OPTIONS }) },
  },
  {
    name: 'options TypeScript 7 removed',
    files: {
      'tsconfig.json': JSON.stringify({
        compilerOptions: {
          ...PINNED_OPTIONS,
          target: 'es5',
          module: 'amd',
          moduleResolution: 'node',
          outFile: 'out.js',
          downlevelIteration: true,
          esModuleInterop: false,
          allowSyntheticDefaultImports: false,
          alwaysStrict: false,
        },
      }),
    },
  },
  {
    name: 'options only TypeScript 7 knows',
    files: {
      'tsconfig.json': JSON.stringify({
        compilerOptions: {
          ...PINNED_OPTIONS,
          checkers: 4,
          deduplicatePackages: true,
          disableDynamicImportExtensionRewriting: true,
          pprofDir: 'profiles',
          quiet: true,
          singleThreaded: true,
        },
      }),
    },
  },
  {
    name: 'an edition only TypeScript 7 knows',
    files: {
      'tsconfig.json': JSON.stringify({
        compilerOptions: { ...PINNED_OPTIONS, target: 'es2026', lib: ['ES2026'] },
      }),
    },
  },
  {
    name: 'a solution config with an option only TypeScript 7 knows',
    files: {
      'tsconfig.json': JSON.stringify({
        files: [],
        references: [{ path: './other' }],
        compilerOptions: { ...PINNED_OPTIONS, checkers: 4 },
      }),
    },
  },
  {
    name: 'options TypeScript 5.5 removed along an extends chain',
    files: {
      'configs/base.json': JSON.stringify({
        compilerOptions: {
          ...PINNED_OPTIONS,
          importsNotUsedAsValues: 'error',
          paths: { '@gen/*': ['../gen/*'] },
        },
      }),
      'configs/shared.json': JSON.stringify({
        extends: './base',
        compilerOptions: { ...PINNED_OPTIONS, suppressImplicitAnyIndexErrors: true },
      }),
      'tsconfig.json': JSON.stringify({
        extends: './configs/shared.json',
        compilerOptions: { ...PINNED_OPTIONS, preserveValueImports: true },
      }),
      'gen/value.ts': 'export declare const value: string | null;\n',
      'src/consumer.ts': [
        "import { value } from '@gen/value';",
        ...CONSUMER.split('\n').slice(1),
      ].join('\n'),
    },
  },
];

const roots: string[] = [];

afterAll(() => {
  for (const root of roots) rmSync(root, { recursive: true, force: true });
});

describe('lintWithOxlint with the project tsconfig', () => {
  it.each(PROJECTS)('accepts $name', async ({ files, types }) => {
    const root = createProject('nitpicker-oxlint-stage-tsconfig-test-', {
      'policy.mjs': TYPED_POLICY,
      'tsconfig.nitpicker.json': lintConfig(types),
      'src/consumer.ts': CONSUMER,
      ...files,
    });
    roots.push(root);

    const results = await lintProject({
      root,
      patterns: ['src/consumer.ts'],
      projectConfigName: 'tsconfig.nitpicker.json',
    });

    expect(
      results.flatMap((result) => result.messages.map(({ ruleId, line }) => ({ ruleId, line }))),
    ).toEqual([{ ruleId: '@typescript-eslint/no-unnecessary-type-assertion', line: 3 }]);
    expect(results.map((result) => path.basename(result.filePath))).toEqual(['consumer.ts']);
  });
});

const HOISTED_CONSUMER = [
  'export const needed = hoistedValue as string;',
  'export const redundant = hoistedValue as string | null;',
  '',
].join('\n');
const HOISTED_GLOBAL = 'declare const hoistedValue: string | null;\n';

const HOISTED_LAYOUTS = [
  {
    name: 'listed @types package',
    types: ['hoisted'],
    file: 'node_modules/@types/hoisted/index.d.ts',
  },
  {
    name: 'package subpath',
    types: ['hoisted/globals'],
    file: 'node_modules/hoisted/globals.d.ts',
  },
];

describe('lintWithOxlint in a workspace package', () => {
  it.each(HOISTED_LAYOUTS)('sees a $name hoisted above the package', async ({ types, file }) => {
    const workspace = createProject('nitpicker-oxlint-stage-tsconfig-test-', {
      [file]: HOISTED_GLOBAL,
      'pkg/node_modules/.keep': '',
      'pkg/policy.mjs': TYPED_POLICY,
      'pkg/tsconfig.nitpicker.json': lintConfig(types),
      'pkg/tsconfig.json': JSON.stringify({ compilerOptions: PINNED_OPTIONS }),
      'pkg/src/consumer.ts': HOISTED_CONSUMER,
    });
    roots.push(workspace);

    const results = await lintProject({
      root: path.join(workspace, 'pkg'),
      patterns: ['src/consumer.ts'],
      projectConfigName: 'tsconfig.nitpicker.json',
    });

    expect(
      results.flatMap((result) => result.messages.map(({ ruleId, line }) => ({ ruleId, line }))),
    ).toEqual([{ ruleId: '@typescript-eslint/no-unnecessary-type-assertion', line: 2 }]);
  });
});

describe('lintWithOxlint with a tsconfig oxlint rejects', () => {
  it('fails loudly instead of dropping the type-aware findings', async () => {
    const options = { module: 'esnext', moduleResolution: 'node16' };
    const root = createProject('nitpicker-oxlint-stage-tsconfig-test-', {
      'policy.mjs': TYPED_POLICY,
      'tsconfig.nitpicker.json': lintConfig(),
      'tsconfig.json': JSON.stringify({ compilerOptions: { ...PINNED_OPTIONS, ...options } }),
      'src/consumer.ts': CONSUMER,
    });
    roots.push(root);

    const failure = lintProject({
      root,
      patterns: ['src/consumer.ts'],
      projectConfigName: 'tsconfig.nitpicker.json',
    });

    await expect(failure).rejects.toThrow(
      /^oxlint rejected the tsconfig .* type-aware lint rule: /u,
    );
    await expect(failure).rejects.toThrow(/'module' must be set to 'Node16'/u);
    await expect(failure).rejects.toThrow(
      /troubleshooting\.md#the-typescript-config-cannot-be-read$/u,
    );
  });
});

describe('the stage of a project', () => {
  function stagedConfig(files: Readonly<Record<string, string>>, configName = 'tsconfig.json') {
    const root = createProject('nitpicker-oxlint-stage-config-test-', files);
    roots.push(root);
    const project = path.join(root, 'proj');
    const { root: stageRoot, stage } = createStage(project, path.join(project, configName));
    roots.push(stageRoot);
    return { project, config: parseJson(readFileSync(path.join(stage, 'tsconfig.json'), 'utf8')) };
  }

  it('rebases the relative entries of an extends list and leaves package names alone', () => {
    const { project, config } = stagedConfig({
      'proj/tsconfig.json': JSON.stringify({ extends: ['./a.json', '../b.json', '@scope/base'] }),
      'proj/a.json': '{}',
      'b.json': '{}',
      'proj/node_modules/@scope/base/tsconfig.json': '{}',
    });

    expect(fieldOf(config, 'extends')).toEqual([
      path.join(project, 'a.json'),
      path.resolve(project, '../b.json'),
      '@scope/base',
    ]);
  });

  it('leaves a single package name in extends alone', () => {
    const { config } = stagedConfig({
      'proj/tsconfig.json': JSON.stringify({ extends: '@scope/base' }),
      'proj/node_modules/@scope/base/tsconfig.json': '{}',
    });

    expect(fieldOf(config, 'extends')).toBe('@scope/base');
  });

  it('lists the type definition files the stage cannot resolve next to the config files', () => {
    const { project, config } = stagedConfig(
      {
        'proj/config/tsconfig.json': JSON.stringify({
          files: ['src/a.ts'],
          compilerOptions: { types: ['ambient'], lib: ['ES2022'] },
        }),
        'proj/config/node_modules/@types/ambient/index.d.ts': 'export {};\n',
      },
      'config/tsconfig.json',
    );

    expect(fieldOf(config, 'files')).toEqual([
      'src/a.ts',
      `${project.replaceAll('\\', '/')}/config/node_modules/@types/ambient/index.d.ts`,
    ]);
  });

  it('checks the program with one type checker', () => {
    const { config } = stagedConfig({
      'proj/tsconfig.json': JSON.stringify({
        compilerOptions: { strict: true, types: [], lib: ['ES2022'] },
      }),
    });

    expect(fieldOf(config, 'compilerOptions')).toEqual({
      checkers: 1,
      noEmit: true,
      strict: true,
      types: [],
      lib: ['ES2022'],
    });
  });

  it('refuses a lint config that is not valid JSON and leaves no stage behind', () => {
    const root = createProject('nitpicker-oxlint-stage-config-test-', {
      'proj/tsconfig.json': '{ "compilerOptions": ',
    });
    roots.push(root);
    const project = path.join(root, 'proj');

    expect(() => createStage(project, path.join(project, 'tsconfig.json'))).toThrow(
      `Lint TypeScript config ${path.join(project, 'tsconfig.json')} is not valid JSON`,
    );
  });

  it('hides the nested configs of the folders that hold listed files, not the root one', () => {
    const root = createProject('nitpicker-oxlint-stage-hide-test-', {
      'tsconfig.json': '{}',
      'pkg/tsconfig.json': '{}',
      'pkg/a.ts': 'export {};\n',
      'b.ts': 'export {};\n',
    });
    roots.push(root);
    const { root: stageRoot, stage } = createStage(root, undefined);
    roots.push(stageRoot);
    hideNestedTypeScriptConfigs(stage, root, ['b.ts']);
    const before = readFileSync(path.join(stage, 'tsconfig.json'), 'utf8');
    hideNestedTypeScriptConfigs(stage, root, ['pkg/a.ts']);

    expect([before, readdirSync(path.join(stage, 'pkg'))]).toEqual(['{}', ['a.ts']]);
  });
});
