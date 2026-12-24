import { readFileSync } from 'node:fs';
import { PACKAGE_ROOT } from '../../../core/tooling/tool-resolution.mts';
import { describe, expect, it } from 'vitest';
import { fieldOf, parseJson, textOf } from '../../../shared/values/readers.mts';
import { policyHash } from '../../../core/diff/reporting/report-model.mts';
import {
  ESLINT_PLUGIN_PACKAGES as UNTYPED_ESLINT_PLUGIN_PACKAGES,
  resolveAnalyzerVersion as untypedResolveAnalyzerVersion,
  testRunnerAnalyzerVersion,
} from './analyzer-versions.mts';

type ToolOptions = { projectRoot?: string | undefined; packageRoot?: string | undefined };
type Resolver = (name: string, options?: ToolOptions) => ReturnType<typeof resolvedTool>;

const ESLINT_PLUGIN_PACKAGES: readonly string[] = UNTYPED_ESLINT_PLUGIN_PACKAGES;

const resolveAnalyzerVersion: (
  analyzer: string,
  projectRoot: string,
  options: { resolve: Resolver; bundled?: boolean; installed?: () => boolean },
) => string = untypedResolveAnalyzerVersion;

const runnerVersion: (
  analyzer: string,
  projectRoot: string,
  options: { resolve: Resolver; configuredRunner: string },
) => string = testRunnerAnalyzerVersion;

function resolvedTool(version: string) {
  return { root: '/tool', version, binPath: undefined };
}

function fakeResolver(overrides: Readonly<Record<string, string>> = {}) {
  return (name: string) => resolvedTool(overrides[name] ?? '1.0.0');
}

function hashFor(overrides: Readonly<Record<string, string>>) {
  const version = resolveAnalyzerVersion('coding-standards', '/project', {
    resolve: fakeResolver(overrides),
  });
  return policyHash([
    { name: 'coding-standards', version, configurationHash: 'config', exclusions: [] },
  ]);
}

describe('ESLint analyzer versions', () => {
  it('records every ESLint plugin version and the nitpicker plugin version', () => {
    const version = resolveAnalyzerVersion('coding-standards', '/project', {
      resolve: fakeResolver(),
    });

    const packageVersion = textOf(
      fieldOf(parseJson(readFileSync(`${PACKAGE_ROOT}/package.json`, 'utf8')), 'version'),
    );
    const plugins = ESLINT_PLUGIN_PACKAGES.map((plugin) => `${plugin}@1.0.0`);
    expect(version).toBe(
      `eslint@1.0.0;typescript@1.0.0;plugins:${[...plugins, `nitpicker-plugin@${packageVersion}`].join(',')};oxlint@1.0.0,oxlint-tsgolint@1.0.0`,
    );
  });

  it.each(ESLINT_PLUGIN_PACKAGES)('changes the policy hash when %s changes version', (plugin) => {
    expect(hashFor({ [plugin]: '2.0.0' })).not.toBe(hashFor({}));
  });

  it('keeps the policy hash stable when no version changes', () => {
    expect(hashFor({})).toBe(hashFor({}));
  });

  it('leaves non-ESLint analyzer versions free of plugin versions', () => {
    expect(resolveAnalyzerVersion('prettier-format', '/project', { resolve: fakeResolver() })).toBe(
      '1.0.0',
    );
  });

  it('records the project, native and source-reading TypeScript versions for the type check', () => {
    const resolve = fakeResolver({ typescript: '5.9.3', '@typescript/native': '7.0.2' });

    expect(
      resolveAnalyzerVersion('typescript-typecheck', '/project', {
        resolve,
        bundled: false,
        installed: () => true,
      }),
    ).toBe('5.9.3;@typescript/native@7.0.2;5.9.3');
    expect(
      resolveAnalyzerVersion('typescript-typecheck', '/project', {
        resolve,
        bundled: false,
        installed: () => false,
      }),
    ).toBe('none;@typescript/native@7.0.2;5.9.3');
  });

  it('records the bundled TypeScript API when the installed typescript has none', () => {
    const resolve = fakeResolver({ typescript: '7.0.2', 'typescript-js-api': '6.0.3' });

    const bundled = { resolve, bundled: true };

    expect(resolveAnalyzerVersion('structure', '/project', bundled)).toBe('js-api-6.0.3');
    expect(resolveAnalyzerVersion('crap', '/project', { resolve, bundled: false })).toBe('7.0.2');
    expect(
      resolveAnalyzerVersion('typescript-typecheck', '/project', {
        ...bundled,
        installed: () => true,
      }),
    ).toBe('7.0.2;@typescript/native@1.0.0;js-api-6.0.3');
    expect(resolveAnalyzerVersion('coupling', '/project', bundled)).toBe(
      '1.0.0;typescript@js-api-6.0.3',
    );
    expect(resolveAnalyzerVersion('entry-points', '/project', { resolve, bundled: false })).toBe(
      '1.0.0;typescript@7.0.2',
    );
    expect(resolveAnalyzerVersion('eslint-lint', '/project', bundled)).toBe(
      resolveAnalyzerVersion('eslint-lint', '/project', { resolve, bundled: false }).replace(
        ';typescript@7.0.2;',
        ';typescript@js-api-6.0.3;',
      ),
    );
  });

  it('names the test runner and its version for coverage, test console and mutation', () => {
    const resolve = fakeResolver({
      vitest: '4.1.11',
      jest: '30.5.2',
      '@stryker-mutator/core': '10.0.0',
    });

    expect(resolveAnalyzerVersion('coverage', '/project', { resolve })).toBe('vitest@4.1.11');
    expect(resolveAnalyzerVersion('test-console', '/project', { resolve })).toBe('vitest@4.1.11');
    expect(runnerVersion('test-console', '/project', { resolve, configuredRunner: 'jest' })).toBe(
      'jest@30.5.2',
    );
    expect(runnerVersion('mutation', '/project', { resolve, configuredRunner: 'jest' })).toBe(
      '10.0.0;jest@30.5.2;@typescript/native@1.0.0',
    );
    expect(runnerVersion('coverage', '/project', { resolve, configuredRunner: 'node' })).toBe(
      `node@${process.versions.node}`,
    );
  });
});

describe('package-bundled analyzer versions', () => {
  it.each(['crap', 'structure'])(
    'resolves %s from the TypeScript package of nitpicker, not from the project',
    (analyzer) => {
      const calls: { name: string; projectRoot: string | undefined }[] = [];
      const resolve = (name: string, options?: ToolOptions) => {
        calls.push({ name, projectRoot: options?.projectRoot });
        return resolvedTool('5.4.3');
      };

      expect(resolveAnalyzerVersion(analyzer, '/project', { resolve })).toBe('5.4.3');
      expect(calls).toEqual([{ name: 'typescript', projectRoot: PACKAGE_ROOT }]);
    },
  );
});

describe('analyzer versions of tools that have no fixed mapping', () => {
  it('names the package after a configured runner that has no package of its own', () => {
    expect(
      runnerVersion('coverage', '/project', {
        resolve: fakeResolver({ tap: '3.1.0' }),
        configuredRunner: 'tap',
      }),
    ).toBe('tap@3.1.0');
  });

  it('refuses an analyzer that no tool is configured for', () => {
    expect(() =>
      resolveAnalyzerVersion('spelling', '/project', { resolve: fakeResolver() }),
    ).toThrow(new Error('No tool is configured for analyzer spelling'));
  });
});
