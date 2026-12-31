import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { importedFiles } from '../../../shared/import-closure.mts';

const REPOSITORY_ROOT = fileURLToPath(new URL('../../../', import.meta.url));
const RUNNER = 'languages/typescript/adapters/eslint-runner.mts';
const TYPE_ONLY_STATEMENT = /^\s*(?:import|export)\s+type\b[^;]*;/gmu;
const LAZY_IMPORT = /(?<!^(?:\S.*)?\bawait )\bimport\s*\(/gmu;
const PACKAGE_IMPORT = /^\s*(?:import|export)\s+(?!type\b)[^;]*?from\s*['"]([^.'"][^'"]*)['"]/gmu;
const PLUGIN_PACKAGE =
  /^(?:eslint|typescript-eslint|@typescript-eslint\/.+|(?:@[^/]+\/)?eslint-plugin.*)$/u;
const POLICY_MODULE = new RegExp(
  [
    String.raw`^languages/typescript/preset/(?:defaults/`,
    String.raw`|eslint-config/(?:policies/|logic/logic-rules)`,
    String.raw`|eslint-plugin/(?:index|plugin-rules|(?:eager-)?rules\.generated|registry/))`,
  ].join(''),
  'u',
);

function startupSource(source: string): string {
  return source.replaceAll(LAZY_IMPORT, 'lazy(');
}

function runtimeSource(file: string): string {
  return readFileSync(`${REPOSITORY_ROOT}${file}`, 'utf8').replaceAll(TYPE_ONLY_STATEMENT, '');
}

function runtimeClosure(entry: string, read = runtimeSource): Map<string, string> {
  const sources = new Map<string, string>();
  const pending = [entry];
  for (const file of pending) {
    if (!sources.has(file)) {
      const source = read(file);
      sources.set(file, source);
      pending.push(...importedFiles(file, source, REPOSITORY_ROOT));
    }
  }
  return sources;
}

function packagesOf(sources: ReadonlyMap<string, string>): string[] {
  return [...sources.values()].flatMap((source) =>
    [...source.matchAll(PACKAGE_IMPORT)].map((match) => match[1] ?? ''),
  );
}

describe('ESLint runner imports', () => {
  const closure = runtimeClosure(RUNNER, (file) => startupSource(runtimeSource(file)));

  it('loads no lint policy module when it starts: a plan or a lint loads the policy', () => {
    expect([...closure.keys()].filter((file) => POLICY_MODULE.test(file))).toEqual([]);
  });

  it('loads no ESLint plugin package when it starts', () => {
    expect(packagesOf(closure).filter((name) => PLUGIN_PACKAGE.test(name))).toEqual([]);
  });

  it('loads only the own rules of the policy later, for a plan by that policy', () => {
    const reached = [...runtimeClosure(RUNNER).keys()].filter((file) => POLICY_MODULE.test(file));

    expect(reached).toEqual(['languages/typescript/preset/eslint-plugin/index.mts']);
  });
});
