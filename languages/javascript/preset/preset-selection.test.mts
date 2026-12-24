import { describe, expect, it } from 'vitest';
import { presetAnalyzers } from '../../../core/configuration/preset-analyzers.mts';
import { createHygieneAnalyzers } from '../../../shared/hygiene/analyzers.mts';
import type { PackageAnalyzer } from '../../typescript/preset/diff/typed/analyzer-types.mts';
import type { Layout as ProjectLayout } from '../../typescript/adapters/typed/head-policy.mts';
import { type Analyzer, analyzersOf } from '../../../shared/values/analyzers.mts';
import {
  applyLayout,
  applyThresholds,
  configuredAnalyzers,
  javascriptAnalyzers,
} from '../../typescript/preset/diff/configured-analyzers.mts';
import {
  readHeadPolicy as untypedReadHeadPolicy,
  readLayout as untypedReadLayout,
} from '../../typescript/preset/head-policy.mts';
import {
  type ResolvedHeadPolicy,
  resolveHeadPolicy,
  withHeadPolicyFile,
} from '../../typescript/adapters/dependency-graph/typed/head-policy-views.mts';
import {
  resolveLayout as untypedResolveLayout,
  resolveLayoutFor as untypedResolveLayoutFor,
} from '../../typescript/preset/layout.mts';
import { createQualityChecks as untypedCreateQualityChecks } from '../../typescript/preset/quality-checks.mts';
import { isJavascriptPolicy, JAVASCRIPT_PRESET } from './javascript-preset.mts';
import { fileURLToPath } from 'node:url';
import { checkoutModuleUrl } from '../../../shared/paths/checkout-module.mts';
import { loadLanguages, DEFAULT_PRESET } from '../../../core/languages/language-table.mts';

await loadLanguages([DEFAULT_PRESET, 'java', 'python', 'go']);

type Layout = ProjectLayout & {
  readonly unitTestGlobs: readonly string[];
  readonly entryExtensions: readonly string[];
};
type PresetAnalyzer = Analyzer & {
  readonly createInvocation: (context: {
    readonly projectRoot: string;
    readonly policyRoot: string;
    readonly toolRoot: string;
  }) => { readonly args: readonly string[] };
};
type QualityCheck = {
  readonly name: string;
  readonly patterns?: readonly string[];
  readonly configurationFiles: readonly string[];
};

type QualityChecks = {
  create(layout?: Layout): {
    readonly staticChecks: QualityCheck[];
    readonly qualityAreaChecks: QualityCheck[];
  };
};

const readHeadPolicy = untypedReadHeadPolicy;
const readLayout: (environment: Readonly<Record<string, string>>) => Layout = untypedReadLayout;
const resolveLayout: (config?: object, roots?: string[], options?: { javascript: true }) => Layout =
  untypedResolveLayout;
const resolveLayoutFor: (policy?: ResolvedHeadPolicy) => Layout = untypedResolveLayoutFor;
const createQualityChecks: QualityChecks['create'] = untypedCreateQualityChecks;

function hasInvocation(analyzer: Analyzer): analyzer is PresetAnalyzer {
  return typeof analyzer['createInvocation'] === 'function';
}

const entryPath = fileURLToPath(
  checkoutModuleUrl(new URL('../../../core/bin.mjs', import.meta.url)),
);

const packageRoot = fileURLToPath(new URL('../../..', import.meta.url));
const javascriptPolicy = resolveHeadPolicy({ preset: JAVASCRIPT_PRESET });

const packageAnalyzers = configuredAnalyzers({});
const javascriptPackageAnalyzers = javascriptAnalyzers({});

function analyzerNames(analyzers: readonly Analyzer[]): string[] {
  return analyzers.map(({ name }) => name);
}

function fingerprint(analyzers: readonly Analyzer[]) {
  return analyzers.filter(hasInvocation).map(({ name, configurationHash, createInvocation }) => ({
    name,
    configurationHash,
    args: createInvocation({ projectRoot: '/p', policyRoot: '/p', toolRoot: packageRoot }).args,
  }));
}

function prettierPatterns(layout: Layout): readonly string[] | undefined {
  return createQualityChecks(layout).staticChecks.find(({ name }) => name === 'prettier-format')
    ?.patterns;
}

describe('preset selection', () => {
  it('runs the TypeScript analyzers for the typescript preset and for no preset', () => {
    const expected = fingerprint([
      ...packageAnalyzers,
      ...analyzersOf(createHygieneAnalyzers(entryPath)),
    ]);

    expect(fingerprint(presetAnalyzers({ preset: DEFAULT_PRESET }, undefined, {}))).toEqual(
      expected,
    );
    expect(fingerprint(presetAnalyzers({}, undefined, {}))).toEqual(expected);
  });

  it('runs the JavaScript analyzer set for the javascript preset', () => {
    const selected = fingerprint(presetAnalyzers({ preset: JAVASCRIPT_PRESET }, undefined, {}));

    expect(selected).toEqual(
      fingerprint([
        ...javascriptPackageAnalyzers,
        ...analyzersOf(createHygieneAnalyzers(entryPath)),
      ]),
    );
    expect(selected).not.toEqual(fingerprint(packageAnalyzers));
  });

  it('adds the repository hygiene checks to every preset', () => {
    const presets = [DEFAULT_PRESET, JAVASCRIPT_PRESET, 'java', 'kotlin', 'python'];
    expect(
      presets.map((preset) => analyzerNames(presetAnalyzers({ preset }, undefined, {})).at(-1)),
    ).toEqual(presets.map(() => 'repository-hygiene'));
  });

  it('prefers injected analyzers over any preset', () => {
    const injected = [{ name: 'custom' }];
    expect(presetAnalyzers({ preset: 'python' }, injected, {})).toBe(injected);
  });

  it('runs the same checks as the TypeScript preset', () => {
    expect(analyzerNames(javascriptPackageAnalyzers)).toEqual(analyzerNames(packageAnalyzers));
  });

  it('recognises the javascript preset in a head policy only', () => {
    expect(isJavascriptPolicy({ preset: JAVASCRIPT_PRESET })).toBe(true);
    expect(isJavascriptPolicy({ preset: DEFAULT_PRESET })).toBe(false);
    expect(isJavascriptPolicy({})).toBe(false);
    expect(isJavascriptPolicy(undefined)).toBe(false);
  });
});

describe('head policy preset', () => {
  it('carries the javascript preset to the runners', () => {
    expect(javascriptPolicy.preset).toBe(JAVASCRIPT_PRESET);
    withHeadPolicyFile(javascriptPolicy, (policyFile) => {
      const environment = { NITPICKER_POLICY: policyFile };
      expect(readHeadPolicy(environment).preset).toBe(JAVASCRIPT_PRESET);
      const { javascript, entryExtensions } = readLayout(environment);
      expect({ javascript, entryExtensions }).toEqual({
        javascript: true,
        entryExtensions: ['js', 'mjs', 'cjs', 'jsx', 'ts', 'mts', 'cts'],
      });
    });
  });

  it('leaves the head policy of other presets without a preset key', () => {
    const policies = [DEFAULT_PRESET, 'java', undefined].map((preset) =>
      resolveHeadPolicy({ preset }),
    );
    expect(policies.map((policy) => 'preset' in policy)).toEqual(policies.map(() => false));
    withHeadPolicyFile(resolveHeadPolicy({}), (policyFile) => {
      const { javascript, entryExtensions } = readLayout({ NITPICKER_POLICY: policyFile });
      expect({ javascript, entryExtensions }).toEqual({
        javascript: false,
        entryExtensions: ['ts'],
      });
    });
    expect(readLayout({}).javascript).toBe(false);
  });
});

describe('javascript layout', () => {
  it('lints every unit test under the source and test roots for JavaScript', () => {
    expect(resolveLayout({}, [], { javascript: true }).unitTestGlobs).toEqual([
      'src/**/__tests__/**/*.{ts,mts,cts,js,mjs,cjs,jsx}',
      'test/unit/**/*.{ts,mts,cts,js,mjs,cjs,jsx}',
      'tests/unit/**/*.{ts,mts,cts,js,mjs,cjs,jsx}',
      '__tests__/unit/**/*.{ts,mts,cts,js,mjs,cjs,jsx}',
      'e2e/unit/**/*.{ts,mts,cts,js,mjs,cjs,jsx}',
    ]);
    expect(resolveLayout({}, []).unitTestGlobs).toEqual([
      'src/**/__tests__/**/*.ts',
      'test/unit/**/*.ts',
      'tests/unit/**/*.ts',
      '__tests__/unit/**/*.ts',
      'e2e/unit/**/*.ts',
    ]);
  });

  it('reads .ts and .jsx files as part of the project and leaves .tsx files outside it', () => {
    const layout = resolveLayout({}, [], { javascript: true });
    expect(layout.sourceGlobs).toEqual(['src/**/*.{ts,mts,cts,js,mjs,cjs,jsx}']);
    const read = [
      'src/main/a.ts',
      'src/main/a.mts',
      'src/main/a.cjs',
      'src/main/a.js',
      'src/main/a.jsx',
    ];
    const left = ['src/main/a.tsx'];
    expect(read.map((file) => layout.isSourceFile(file))).toEqual(read.map(() => true));
    expect(left.map((file) => layout.isSourceFile(file))).toEqual(left.map(() => false));
    expect(layout.isRunnableTestFile('test/a.test.jsx')).toBe(true);
    expect(layout.isRunnableTestFile('test/a.test.tsx')).toBe(false);
    expect(layout.isRunnableTestFile('test/a.test.cts')).toBe(true);
    expect(resolveLayout().isSourceFile('src/main/a.jsx')).toBe(true);
  });

  it('resolves the layout of a policy', () => {
    expect(resolveLayoutFor(javascriptPolicy).javascript).toBe(true);
    expect(resolveLayoutFor(resolveHeadPolicy({})).javascript).toBe(false);
    expect(resolveLayoutFor().javascript).toBe(false);
    const { sourceRoots, exclude, javascript } = resolveLayoutFor(
      resolveHeadPolicy({
        preset: JAVASCRIPT_PRESET,
        layout: { sourceRoots: ['lib'] },
        exclude: ['x/**'],
      }),
    );
    expect({ sourceRoots, exclude, javascript }).toEqual({
      sourceRoots: ['lib'],
      exclude: ['x/**'],
      javascript: true,
    });
  });

  it('keeps the default layout flags off', () => {
    const layout = resolveLayout();
    expect(layout.javascript).toBe(false);
    expect(layout.entryExtensions).toEqual(['ts']);
  });
});

describe('javascript prettier patterns', () => {
  it('check the JavaScript and TypeScript extensions of a JavaScript project', () => {
    expect(prettierPatterns(resolveLayout({}, [], { javascript: true }))).toEqual([
      'src/**/*.{ts,mts,cts,js,mjs,cjs,jsx,json,yaml,yml}',
      'test/**/*.{ts,mts,cts,js,mjs,cjs,jsx,json}',
      'tests/**/*.{ts,mts,cts,js,mjs,cjs,jsx,json}',
      '__tests__/**/*.{ts,mts,cts,js,mjs,cjs,jsx,json}',
      'e2e/**/*.{ts,mts,cts,js,mjs,cjs,jsx,json}',
      '*.{ts,mts,cts,js,mjs,cjs,jsx,json}',
    ]);
    expect(prettierPatterns(resolveLayout())).toEqual([
      'src/**/*.{ts,tsx,mts,mjs,json,yaml,yml}',
      'test/**/*.{ts,tsx,mts,mjs,json}',
      'tests/**/*.{ts,tsx,mts,mjs,json}',
      '__tests__/**/*.{ts,tsx,mts,mjs,json}',
      'e2e/**/*.{ts,tsx,mts,mjs,json}',
      '*.{ts,tsx,mts,mjs,json}',
    ]);
  });

  it('watch the javascript preset file in the policy hash of every check it shapes', () => {
    const { staticChecks, qualityAreaChecks } = createQualityChecks();
    const shaped = [
      ...staticChecks.filter(({ name }) =>
        ['typescript-typecheck', 'prettier-format'].includes(name),
      ),
      ...qualityAreaChecks.filter(({ name }) =>
        ['duplicates', 'dead-code', 'coverage', 'crap', 'mutation'].includes(name),
      ),
    ];
    expect(shaped.map(({ name }) => name).sort()).toEqual([
      'coverage',
      'crap',
      'dead-code',
      'duplicates',
      'mutation',
      'prettier-format',
      'typescript-typecheck',
    ]);
    expect(
      shaped.map((check) => [
        check.name,
        check.configurationFiles.includes('languages/javascript/preset/javascript-preset.mjs'),
      ]),
    ).toEqual(shaped.map((check) => [check.name, true]));
  });
});

describe('javascript analyzers with a customized policy', () => {
  const customized = resolveHeadPolicy({
    preset: JAVASCRIPT_PRESET,
    layout: { sourceRoots: ['lib'] },
  });

  function invocation(analyzers: readonly Analyzer[], name: string) {
    return analyzers
      .filter(hasInvocation)
      .find((analyzer) => analyzer.name === name)
      ?.createInvocation({ projectRoot: '/p', policyRoot: '/p', toolRoot: packageRoot });
  }

  it('rebuild with the project roots and keep the JavaScript pipeline', () => {
    const rebuilt = applyLayout(javascriptPackageAnalyzers, customized, {});
    expect(rebuilt).not.toBe(javascriptPackageAnalyzers);
    expect(analyzerNames(rebuilt)).toEqual(analyzerNames(javascriptPackageAnalyzers));
    const underLib = (name: string) =>
      invocation(rebuilt, name)?.args.filter((argument) => argument.startsWith('lib/'));
    expect(underLib('eslint-lint')).toEqual([
      'lib/**/*.{ts,mts,cts,js,mjs,cjs,jsx}',
      'lib/**/*.{test,spec}.{ts,mts,cts,js,mjs,cjs,jsx}',
      'lib/**/*.e2e-spec.{ts,mts,cts,js,mjs,cjs,jsx}',
    ]);
    expect(underLib('prettier-format')).toEqual([
      'lib/**/*.{ts,mts,cts,js,mjs,cjs,jsx,json,yaml,yml}',
    ]);
  });

  it('keep the shared analyzer set when only the preset is chosen', () => {
    expect(applyLayout(javascriptPackageAnalyzers, javascriptPolicy, {})).toBe(
      javascriptPackageAnalyzers,
    );
  });

  it('rebuild the shared analyzers of either preset and replace nothing else', () => {
    const custom: PackageAnalyzer = {
      name: 'custom',
      cacheKeyFiles: [],
      createInvocation() {
        return { args: [] };
      },
    };
    expect(applyLayout([custom], customized, {})).toEqual([custom]);
    const rebuiltTypescript = applyLayout(packageAnalyzers, customized, {});
    expect(analyzerNames(rebuiltTypescript)).toEqual(analyzerNames(packageAnalyzers));
  });

  it('apply the crap limit with the javascript layout', () => {
    const limited = applyThresholds(
      javascriptPackageAnalyzers,
      { thresholds: { crapLimit: 7 }, headPolicy: customized },
      {},
    );
    const crap = limited.find(({ name }) => name === 'crap');
    expect(crap).not.toBe(javascriptPackageAnalyzers.find(({ name }) => name === 'crap'));
    expect(
      applyThresholds(javascriptPackageAnalyzers, { thresholds: {}, headPolicy: customized }, {}),
    ).toBe(javascriptPackageAnalyzers);
  });
});
