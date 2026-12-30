import { afterEach, describe, expect, it, vi } from 'vitest';
import { policyPart } from '../test-support/policy-part.mts';
import {
  customPolicy as policy,
  loadConfig,
  temporaryProject,
} from './test-support/layout-config-loading.mts';
import { defaultEntries, selectFilesAndIgnores } from './test-support/layout-readers.mts';
import { type ConfigEntry, sortedUnique } from './test-support/layout-views.mts';

type ForbiddenRule = {
  readonly from: { readonly path: string };
  readonly to: { readonly path: readonly string[] };
};

type ToolConfig = {
  readonly sourcePaths: string[];
  readonly excludes: string[];
  readonly mutate: string[];
  readonly ignorePatterns: string[];
  readonly forbidden: [ForbiddenRule, ...ForbiddenRule[]];
  readonly options: { readonly doNotFollow: { readonly path: string } };
};

function isToolConfig(value: unknown): value is ToolConfig {
  return typeof value === 'object' && value !== null;
}

function defaultToolConfig(module: object): ToolConfig {
  const config: unknown = Reflect.get(module, 'default');
  if (!isToolConfig(config)) {
    throw new TypeError('The config does not export an object');
  }
  return config;
}

type ProductionPolicyConfig = (options: object) => ConfigEntry[];

function isProductionPolicyConfig(value: unknown): value is ProductionPolicyConfig {
  return typeof value === 'function';
}

function buildProduction(module: object): ConfigEntry[] {
  const build: unknown = Reflect.get(module, 'productionPolicyConfig');
  if (!isProductionPolicyConfig(build)) {
    throw new TypeError('The policy does not export productionPolicyConfig');
  }
  return build({});
}

afterEach(() => {
  vi.unstubAllEnvs();
});

describe('package-owned child configs', () => {
  it('eslint.config.mjs has no block with an empty files list in a package without tests', async () => {
    const testFiles = {
      include: [],
      exclude: [],
      includeRegexes: ['^checks/'],
      excludeRegexes: [],
    };
    const withoutTests = { ...policy, tools: { tests: { runner: 'jest', testFiles } } };
    vi.stubEnv('NITPICKER_DIFF_ESLINT_PROJECT_ROOT', temporaryProject({ 'lib/a.ts': '' }));

    const config = await loadConfig(
      'defaults/eslint.config.mjs',
      withoutTests,
      selectFilesAndIgnores,
    );

    expect(config.filter((entry) => entry.files?.length === 0)).toEqual([]);
  });

  it('eslint.config.mjs relaxes the empty-pattern rule only in the Playwright files it lints', async () => {
    vi.stubEnv('NITPICKER_DIFF_ESLINT_PROJECT_ROOT', temporaryProject({}));
    const playwrightFiles = ['lib/main/page.ts', 'spec/page.spec.ts', 'scripts/page.ts'];

    const config = await loadConfig(
      'defaults/eslint.config.mjs',
      { ...policy, playwrightFiles },
      defaultEntries,
    );

    const relaxed = config.filter(
      (entry) =>
        entry.rules?.['no-empty-pattern'] !== undefined &&
        entry.files?.includes('lib/main/page.ts'),
    );

    expect(relaxed.map((entry) => entry.files)).toEqual([
      ['lib/main/page.ts', 'spec/page.spec.ts'],
    ]);
  });

  it('eslint.config.mjs lints the custom roots and ignores excluded paths', async () => {
    vi.stubEnv('NITPICKER_DIFF_ESLINT_PROJECT_ROOT', temporaryProject({}));
    const config = await loadConfig('defaults/eslint.config.mjs', policy, selectFilesAndIgnores);
    const ignores = config.flatMap((entry) =>
      entry.files === undefined ? (entry.ignores ?? []) : [],
    );
    expect(sortedUnique(ignores)).toEqual([
      '**/*.test/{actual,expected}.*',
      '**/*.{actual,expected}.*',
      '**/*.{bundle,min}.{js,cjs,mjs}',
      '**/__fixtures__/**/*',
      '**/__testfixtures__/**/*',
      '**/fixtures/**/*',
      '**/node_modules/',
      '**/node_modules/**',
      '**/test-cases/**/*',
      '**/testdata/**/*',
      '.git/',
      '.stryker-tmp/**',
      'build/**',
      'coverage/**',
      'dist/**',
      'generated/**',
      'lib/legacy/**',
      'reports/quality/**',
      'target/**',
    ]);
    const files = config.flatMap((entry) => entry.files ?? []).flat();
    expect(sortedUnique(files)).toEqual(
      [
        '**/*.cjs',
        '**/*.cts',
        '**/*.js',
        '**/*.mjs',
        '**/*.mts',
        '**/*.ts',
        '**/*.tsx',
        '**/*.{js,mjs,cjs,jsx}',
        '**/*.{test,spec}-d.?(c|m)[jt]s?(x)',
        'lib/**/*.config.*',
        'lib/**/*.e2e-spec.{ts,tsx,mts,cts,js,jsx,mjs,cjs}',
        'lib/**/*.{test,spec}.{ts,tsx,mts,cts,js,jsx,mjs,cjs}',
        'lib/**/*.{ts,tsx,mts,cts,js,jsx,mjs,cjs}',
        'lib/**/.*rc.*',
        'lib/**/__mocks__/**',
        'lib/**/__tests__/**',
        'lib/**/__tests__/**/*.ts',
        'lib/**/test-support/**/*.{ts,tsx,mts,cts,js,jsx,mjs,cjs}',
        'lib/main/features/*/adapters/**/*.{ts,tsx,mts,cts,js,jsx,mjs,cjs}',
        'lib/main/features/*/domain/**/*.{ts,tsx,mts,cts,js,jsx,mjs,cjs}',
        'spec/**/*.{test,spec}.{ts,tsx,mts,cts,js,jsx,mjs,cjs}',
        'spec/**/*.{ts,tsx,mts,cts,js,jsx,mjs,cjs}',
        'spec/unit/**/*.ts',
        '**/__mocks__/**',
        '**/__fixtures__/**',
        '**/fixtures/**',
        '**/stories/**',
        '**/test-support/**',
        '**/.storybook/**',
        '**/mocks/**',
        '**/setupTests.{ts,tsx,mts,cts,js,jsx,mjs,cjs}',
        '**/setup-tests.{ts,tsx,mts,cts,js,jsx,mjs,cjs}',
        '**/test-setup.{ts,tsx,mts,cts,js,jsx,mjs,cjs}',
        '**/vitest.setup.{ts,tsx,mts,cts,js,jsx,mjs,cjs}',
        '**/jest.setup.{ts,tsx,mts,cts,js,jsx,mjs,cjs}',
        '**/*.{stories,story}.{ts,tsx,mts,cts,js,jsx,mjs,cjs}',
      ].sort(),
    );
    expect(files.filter((glob) => glob.startsWith('src/') || glob.startsWith('test'))).toEqual([]);
  });
  it('eslint.config.mjs turns on the script rules typescript-eslint leaves off for .js files', async () => {
    const config = await loadConfig('defaults/eslint.config.mjs', policy, defaultEntries);
    const scriptEntry = config.find(
      (entry) =>
        entry.rules?.['no-var'] === 'error' &&
        entry.files?.includes('lib/**/*.{ts,tsx,mts,cts,js,jsx,mjs,cjs}'),
    );

    expect(scriptEntry?.rules).toEqual({
      'no-var': 'error',
      'prefer-const': ['error', { destructuring: 'any', ignoreReadBeforeAssign: false }],
      'prefer-rest-params': 'error',
      'prefer-spread': 'error',
    });
  });
  it('eslint-config policies/base.mjs and coding-standards.config.mjs follow the same layout', async () => {
    const config = await loadConfig(
      'eslint-config/policies/coding-standards.config.mjs',
      policy,
      selectFilesAndIgnores,
    );
    const ignores = config.flatMap((entry) =>
      entry.files === undefined ? (entry.ignores ?? []) : [],
    );
    expect(sortedUnique(ignores)).toEqual([
      '**/*.test/{actual,expected}.*',
      '**/*.{actual,expected}.*',
      '**/*.{bundle,min}.{js,cjs,mjs}',
      '**/__fixtures__/**/*',
      '**/__testfixtures__/**/*',
      '**/fixtures/**/*',
      '**/node_modules/',
      '**/node_modules/**',
      '**/test-cases/**/*',
      '**/testdata/**/*',
      '.git/',
      'build/**',
      'coverage/**',
      'dist/**',
      'generated/**',
      'lib/legacy/**',
      'reports/quality/**',
      'target/**',
    ]);
    expect([...new Set(config.flatMap((entry) => entry.files ?? []).flat())].sort()).toEqual([
      'lib/**/*.e2e-spec.{ts,tsx,mts,cts,js,jsx,mjs,cjs}',
      'lib/**/*.{test,spec}.{ts,tsx,mts,cts,js,jsx,mjs,cjs}',
      'lib/**/*.{ts,tsx,mts,cts,js,jsx,mjs,cjs}',
      'lib/**/__tests__/**/*.ts',
      'spec/**/*.{ts,tsx,mts,cts,js,jsx,mjs,cjs}',
      'spec/unit/**/*.ts',
    ]);
    const production = await loadConfig('eslint-config/policies/base.mjs', policy, (module) =>
      buildProduction(module).map(({ ignores }) => ({ ignores })),
    );
    expect([...new Set(production.flatMap((entry) => entry.ignores ?? []))].sort()).toEqual([
      '**/node_modules/**',
      '.stryker-tmp/**',
      'build/**',
      'coverage/**',
      'dist/**',
      'generated/**',
      'lib/**/*.e2e-spec.{ts,tsx,mts,cts,js,jsx,mjs,cjs}',
      'lib/**/*.{test,spec}.{ts,tsx,mts,cts,js,jsx,mjs,cjs}',
      'lib/**/__mocks__/**',
      'lib/**/__tests__/**',
      'lib/legacy/**',
      'reports/quality/**',
      'spec/**/*.{ts,tsx,mts,cts,js,jsx,mjs,cjs}',
      'target/**',
    ]);
  });
  it('production policy configs skip the module-load rule for configured entry points', async () => {
    const entryPolicy = {
      ...policy,
      layout: { ...policy.layout, entryPoints: ['lib/tools/run.mjs'] },
    };
    const plain = await loadConfig('eslint-config/policies/base.mjs', policy, buildProduction);
    const withEntries = await loadConfig(
      'eslint-config/policies/base.mjs',
      entryPolicy,
      buildProduction,
    );

    expect(plain.some((entry) => entry.files?.includes('lib/tools/run.mjs'))).toBe(false);
    expect(withEntries.at(-1)).toEqual({
      files: ['lib/tools/run.mjs'],
      rules: { 'nitpicker/report-module-load-effects': 'off' },
    });
  });
  it('eslint-lint carries a production policy with its scope and entry points', async () => {
    const entryPolicy = {
      ...policy,
      layout: { ...policy.layout, entryPoints: ['lib/tools/run.mjs'] },
    };
    const [, ...carried] = await policyPart(['errors', 'logging', 'module-effects'], {
      policy: entryPolicy,
      variables: { NITPICKER_ESLINT_CARRIED: 'eslint-logging,eslint-module-effects,unknown' },
    });
    const ignores = [
      'spec/**/*.{ts,tsx,mts,cts,js,jsx,mjs,cjs}',
      'lib/**/*.{test,spec}.{ts,tsx,mts,cts,js,jsx,mjs,cjs}',
      'lib/**/*.e2e-spec.{ts,tsx,mts,cts,js,jsx,mjs,cjs}',
      'lib/**/__tests__/**',
      'lib/**/__mocks__/**',
    ];

    expect(
      carried.map(({ files, ignores: ignored, rules }) => ({ files, ignored, rules })),
    ).toEqual([
      {
        files: ['lib/**/*.{ts,tsx,mts,cts,js,jsx,mjs,cjs}'],
        ignored: ignores,
        rules: {
          'nitpicker/no-production-console': 'error',
          'nitpicker/structured-catch-logging': 'error',
        },
      },
      {
        files: ['lib/tools/run.mjs'],
        ignored: ignores,
        rules: { 'nitpicker/no-production-console': ['error', { allowStandardStreams: true }] },
      },
      {
        files: ['lib/**/*.{ts,tsx,mts,cts,js,jsx,mjs,cjs}'],
        ignored: ignores,
        rules: { 'nitpicker/report-module-load-effects': 'error' },
      },
      {
        files: ['lib/tools/run.mjs'],
        ignored: ignores,
        rules: { 'nitpicker/report-module-load-effects': 'off' },
      },
    ]);
  });
  it('the logging policy lets entry points reference the standard streams', async () => {
    const entryPolicy = {
      ...policy,
      layout: { ...policy.layout, entryPoints: ['lib/tools/run.mjs'] },
    };
    const config = await loadConfig(
      'eslint-config/policies/logging.config.mjs',
      entryPolicy,
      defaultEntries,
    );

    expect(config.at(-1)).toEqual({
      files: ['lib/tools/run.mjs'],
      rules: {
        'nitpicker/report-module-load-effects': 'off',
        'nitpicker/no-production-console': ['error', { allowStandardStreams: true }],
      },
    });
  });
  it('production policy configs skip the module-load rule for the detected framework entry', async () => {
    const entryPolicy = {
      ...policy,
      layout: { ...policy.layout, entryPoints: ['lib/tools/run.mjs'] },
      frameworks: { defaultExports: [], entryPoints: ['src/main.tsx'] },
    };
    const config = await loadConfig(
      'eslint-config/policies/base.mjs',
      entryPolicy,
      buildProduction,
    );

    expect(config.at(-1)).toEqual({
      files: ['lib/tools/run.mjs', 'src/main.tsx'],
      rules: { 'nitpicker/report-module-load-effects': 'off' },
    });
  });
  it('crap.config.mjs measures the custom source roots and skips excluded paths', async () => {
    const config = await loadConfig('defaults/crap.config.mjs', policy, defaultToolConfig);
    expect(config.sourcePaths).toEqual(['lib']);
    expect(sortedUnique(config.excludes)).toEqual([
      '**/*.d.ts',
      '**/node_modules/**',
      'build/**',
      'coverage/**',
      'dist/**',
      'generated/**',
      'lib/**/*.e2e-spec.{ts,tsx,mts,cts,js,jsx,mjs,cjs}',
      'lib/**/*.{test,spec}.{ts,tsx,mts,cts,js,jsx,mjs,cjs}',
      'lib/legacy/**',
      'reports/quality/**',
      'spec/**/*.{ts,tsx,mts,cts,js,jsx,mjs,cjs}',
      'target/**',
    ]);
  });
  it('stryker.config.mjs mutates the custom source roots and skips excluded paths', async () => {
    const config = await loadConfig('defaults/stryker.config.mjs', policy, defaultToolConfig);
    expect(sortedUnique(config.mutate)).toEqual([
      '!**/*.d.ts',
      '!**/node_modules/**',
      '!build/**',
      '!coverage/**',
      '!dist/**',
      '!generated/**',
      '!lib/**/*.e2e-spec.{ts,tsx,mts,cts,js,jsx,mjs,cjs}',
      '!lib/**/*.{test,spec}.{ts,tsx,mts,cts,js,jsx,mjs,cjs}',
      '!lib/**/__mocks__/**',
      '!lib/**/__tests__/**',
      '!lib/legacy/**',
      '!reports/quality/**',
      '!spec/**/*.{ts,tsx,mts,cts,js,jsx,mjs,cjs}',
      '!target/**',
      'lib/**/*.{ts,tsx,mts,cts,js,jsx,mjs,cjs}',
    ]);
    expect(config.mutate.filter((glob) => glob.includes('src/'))).toEqual([]);
    expect(config.ignorePatterns).toEqual([
      'lib/dist',
      'spec/integration',
      '/reports/quality',
      '.nitpicker-*',
      '!.nitpicker-diff-stryker.*',
      '!.nitpicker-diff-tsconfig.stryker.json',
    ]);
  });
  it('crap.config.mjs and stryker.config.mjs skip test-support/ in a colocated layout', async () => {
    const colocated = { ...policy, layout: { ...policy.layout, colocatedTests: true as const } };
    const crap = await loadConfig('defaults/crap.config.mjs', colocated, defaultToolConfig);
    const separateCrap = await loadConfig('defaults/crap.config.mjs', policy, defaultToolConfig);
    expect(crap.excludes.filter((glob) => !separateCrap.excludes.includes(glob))).toEqual([
      'lib/**/test-support/**',
    ]);
    const stryker = await loadConfig('defaults/stryker.config.mjs', colocated, defaultToolConfig);
    const separateStryker = await loadConfig(
      'defaults/stryker.config.mjs',
      policy,
      defaultToolConfig,
    );
    expect(stryker.mutate.filter((glob) => !separateStryker.mutate.includes(glob))).toEqual([
      '!lib/**/test-support/**',
    ]);
  });
  it('dependency-cruiser.config.mjs rules and exclusions use the custom roots', async () => {
    const config = await loadConfig(
      'defaults/dependency-cruiser.config.mjs',
      policy,
      defaultToolConfig,
    );
    const [productionToTest] = config.forbidden;
    expect(new RegExp(productionToTest.from.path).test('lib/live/a.ts')).toBe(true);
    expect(new RegExp(productionToTest.from.path).test('src/a.ts')).toBe(false);
    const testTarget = new RegExp(productionToTest.to.path.join('|'));
    expect(testTarget.test('spec/helper.ts')).toBe(true);
    expect(testTarget.test('lib/a.test.ts')).toBe(true);
    expect(testTarget.test('test/helper.ts')).toBe(false);
    const doNotFollow = new RegExp(config.options.doNotFollow.path);
    expect(doNotFollow.test('lib/legacy/old.ts')).toBe(true);
    expect(doNotFollow.test('lib/live/new.ts')).toBe(false);
  });
});
