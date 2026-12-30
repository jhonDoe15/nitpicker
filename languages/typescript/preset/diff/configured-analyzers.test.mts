import { existsSync, statSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { fieldOf, numberOr } from '../../../../shared/values/readers.mts';
import { importClosure } from '../../../../shared/import-closure.mts';
import { configuredAnalyzers, javascriptAnalyzers } from './configured-analyzers.mts';
import { applyCustomRules } from './custom-rules.mts';
import type { PackageAnalyzer as Analyzer } from './typed/analyzer-types.mts';
import type { HeadPolicyFile } from '../typed/head-policy-types.mts';

const packageRoot = path.resolve(import.meta.dirname, '../../../..');

function packageFile(candidate: string): string | undefined {
  const relative = path.relative(packageRoot, candidate).split(path.sep).join('/');
  const inside = !(relative.startsWith('../') || path.isAbsolute(relative));
  return inside && existsSync(candidate) && statSync(candidate).isFile() ? relative : undefined;
}

function invocationEntries(analyzer: Analyzer): string[] {
  const { args } = analyzer.createInvocation({
    projectRoot: packageRoot,
    policyRoot: packageRoot,
    toolRoot: packageRoot,
    liveProjectRoot: packageRoot,
    snapshot: 'head',
  });
  return args
    .map((argument) => packageFile(path.resolve(packageRoot, argument)))
    .filter((file): file is string => file !== undefined && /\.m[jt]s$/u.test(file))
    .map((file) => file.replace(/\.mts$/u, '.mjs'));
}

const analyzers: [string, Analyzer][] = [
  ...configuredAnalyzers({}).map((analyzer): [string, Analyzer] => ['typescript', analyzer]),
  ...javascriptAnalyzers({}).map((analyzer): [string, Analyzer] => ['javascript', analyzer]),
];

describe('analyzer cache keys', () => {
  it.each(analyzers.map(([preset, analyzer]) => [`${preset} ${analyzer.name}`, analyzer]))(
    '%s hashes every repository module its run loads',
    (_name, analyzer) => {
      const hashed = new Set(importClosure(analyzer.cacheKeyFiles, packageRoot).keys());
      const entries = invocationEntries(analyzer);
      const loaded = importClosure(entries, packageRoot).keys();

      expect(entries.length).toBeGreaterThan(0);
      expect([...loaded].filter((file) => !hashed.has(file)).sort()).toEqual([]);
    },
  );

  it('hashes the modules the lint rules and boundary rules import', () => {
    function hashedBy(name: string): Map<string, unknown> {
      return importClosure(
        analyzers.find(([, analyzer]) => analyzer.name === name)?.[1].cacheKeyFiles ?? [],
        packageRoot,
      );
    }

    function missing(name: string, files: string[]): string[] {
      return files.filter((file) => !hashedBy(name).has(file));
    }

    expect(
      missing('eslint-lint', [
        'languages/typescript/preset/architecture/strict-boundary-rules.mts',
        'languages/typescript/preset/architecture/strict-layout.mts',
        'languages/typescript/preset/eslint-plugin/rules/security/security-values.mts',
        ...['package-manifest.mts', 'support-files.mts'].map(
          (file) => `languages/typescript/preset/eslint-plugin/rules/dependencies/${file}`,
        ),
      ]),
    ).toEqual([]);
    expect(missing('dependency-architecture', ['shared/paths/glob.mts'])).toEqual([]);
    expect(
      missing('dead-code', [
        'languages/typescript/adapters/quality-areas/reporting/dead-code.mts',
        'shared/hygiene/rules.mts',
      ]),
    ).toEqual([]);
  });
});

const extensions = ['ts', 'tsx', 'mts', 'cts', 'js', 'jsx', 'mjs', 'cjs'];

describe('the type check on a large project', () => {
  it('has a deadline that grows with the files and a memory estimate over what its tsconfig reaches', () => {
    const typecheck: unknown = configuredAnalyzers({}).find(
      ({ name }) => name === 'typescript-typecheck',
    );
    const deadline = fieldOf(typecheck, 'timeoutScale');
    const memory = fieldOf(typecheck, 'memoryScale');

    expect([
      fieldOf(typecheck, 'timeoutMs'),
      fieldOf(deadline, 'perThousandFilesMs'),
      fieldOf(deadline, 'extensions'),
      typeof fieldOf(deadline, 'roots'),
    ]).toEqual([300_000, 120_000, extensions, 'function']);
    expect([
      fieldOf(memory, 'perThousandFilesMegabytes'),
      fieldOf(memory, 'extensions'),
      typeof fieldOf(memory, 'roots'),
    ]).toEqual([70, extensions, 'function']);
  });

  it('starts the longest checks first', () => {
    const priorities = configuredAnalyzers({}).map((analyzer) => ({
      name: analyzer.name,
      priority: numberOr(fieldOf(analyzer, 'executionPriority'), 0),
    }));

    expect(
      priorities
        .filter(({ priority }) => priority > 0)
        .toSorted((left, right) => right.priority - left.priority)
        .map(({ name }) => name),
    ).toEqual([
      'coverage',
      'mutation',
      'eslint-lint',
      'structure',
      'dead-code',
      'duplicates',
      'typescript-typecheck',
    ]);
  });
});

describe('custom rules analyzer', () => {
  const policy: HeadPolicyFile = { customRules: { sources: ['rules/a.yml'], digest: 'abc' } };
  const base = configuredAnalyzers({});
  const names = (list: readonly Analyzer[]) => list.map(({ name }) => name);

  function applied(
    headPolicy: HeadPolicyFile | undefined,
    list: readonly Analyzer[],
  ): readonly Analyzer[] {
    return applyCustomRules(list, headPolicy);
  }

  it('leaves the analyzers alone when the head policy has no rule files', () => {
    expect(applied({ customRules: { sources: [] } }, base)).toBe(base);
    expect(applied(undefined, base)).toBe(base);
  });

  it('appends the analyzer once when the head policy found rule files', () => {
    const added = applied(policy, base);

    expect(names(added)).toEqual([...names(base), 'custom-rules']);
    expect(applied(policy, added)).toBe(added);
    expect(added.at(-1)?.['requiresDependencies']).toBe(false);
    expect(added.at(-1)?.resolveVersion?.(packageRoot)).toBe('2');
  });
});
