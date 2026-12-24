import { readFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { PACKAGE_ROOT } from '../../../../../core/tooling/tool-resolution.mts';
import { TYPESCRIPT_CONFIG_ENVIRONMENT } from '../../../preset/dependency-graph/cruise.mts';
import { isDependencyCruiserOwnedOption } from '../../../preset/project-tools/config-values.mts';
import {
  layeredDependencyCruiserConfig,
  projectExcludePaths,
} from './dependency-cruiser-layers.mts';
import type { CruiserConfig } from './dependency-cruiser-layers.mts';

const POLICY = {
  forbidden: [
    { name: 'no-cycles', severity: 'error', from: { path: '^src' }, to: { circular: true } },
    { severity: 'error', from: { path: '^src/a' }, to: { path: '^src/z' } },
  ],
  required: [],
  options: {
    preserveSymlinks: true,
    doNotFollow: { path: 'node_modules' },
    tsConfig: { fileName: 'tsconfig.quality.json' },
    tsPreCompilationDeps: 'specify',
    enhancedResolveOptions: { extensions: ['.ts', '.js'] },
  },
};
const PROJECT = {
  forbidden: [
    { name: 'no-cycles', severity: 'warn', comment: 'Ours' },
    { name: 'a-not-b', severity: 'error', from: { path: '^src/a' }, to: { path: '^src/b' } },
    { severity: 'error', from: { path: '^src/a' }, to: { path: '^src/z' } },
  ],
  required: [{ name: 'needs-c', severity: 'info', module: { path: '^src/a' }, to: { path: 'c' } }],
  allowed: [{ from: {}, to: {} }],
  allowedSeverity: 'warn',
  options: {
    exclude: { path: ['^src/legacy', '^src/old'] },
    doNotFollow: { path: ['^vendor'], dependencyTypes: ['npm'] },
    includeOnly: '^src/b',
    tsConfig: { fileName: 'tsconfig.json' },
    tsPreCompilationDeps: false,
    moduleSystems: ['cjs'],
    combinedDependencies: true,
    enhancedResolveOptions: { extensions: ['.vue'], conditionNames: ['import'] },
  },
};

const EMPTY_RULES = { forbidden: [], required: [] };
const MERGED_OPTIONS = new Set(['doNotFollow', 'enhancedResolveOptions']);

afterEach(() => {
  vi.unstubAllEnvs();
});

function layered(precedence: string[], project: CruiserConfig = PROJECT): CruiserConfig {
  return layeredDependencyCruiserConfig(POLICY, { precedence, config: project });
}

describe('layered dependency-cruiser config', () => {
  it('keeps the policy config alone without a project layer', () => {
    expect(layeredDependencyCruiserConfig(POLICY, undefined)).toBe(POLICY);
    expect(projectExcludePaths(undefined)).toEqual([]);
  });

  it('lays a project rule over the nitpicker rule of its name when the project comes first', () => {
    const config = layered(['project', 'nitpicker']);
    expect(config).toEqual({
      forbidden: [
        { ...POLICY.forbidden[0], severity: 'warn', comment: 'Ours' },
        PROJECT.forbidden[1],
        POLICY.forbidden[1],
      ],
      required: PROJECT.required,
      allowed: PROJECT.allowed,
      allowedSeverity: 'warn',
      options: {
        ...POLICY.options,
        combinedDependencies: true,
        doNotFollow: { path: 'node_modules|^vendor', dependencyTypes: ['npm'] },
        enhancedResolveOptions: { extensions: ['.ts', '.js'], conditionNames: ['import'] },
      },
    });
    expect(layered(['project'])).toEqual(config);
  });

  it('keeps the nitpicker values of a shared rule when nitpicker comes first', () => {
    expect(layered(['nitpicker', 'project']).forbidden?.[0]).toEqual({
      ...POLICY.forbidden[0],
      comment: 'Ours',
    });
  });

  it('keeps the options nitpicker relies on and adds the project exclusions', () => {
    const owned = {
      preserveSymlinks: true,
      doNotFollow: { path: 'node_modules|^vendor', dependencyTypes: ['npm'] },
      tsConfig: { fileName: 'tsconfig.quality.json' },
      tsPreCompilationDeps: 'specify',
      combinedDependencies: true,
      enhancedResolveOptions: { extensions: ['.ts', '.js'], conditionNames: ['import'] },
    };
    expect([['project'], ['nitpicker', 'project']].map((order) => layered(order).options)).toEqual([
      owned,
      owned,
    ]);
    expect(projectExcludePaths({ precedence: undefined, config: PROJECT })).toEqual([
      '^src/legacy',
      '^src/old',
    ]);
    expect(
      projectExcludePaths({ precedence: undefined, config: { options: { exclude: '^dist' } } }),
    ).toEqual(['^dist']);
  });

  it('reads regular expressions in the project exclusions as their sources', () => {
    const regExp = (source: string) => ({ $nitpickerRegExp: [source, 'u'] });
    const project = {
      options: {
        exclude: { path: [regExp('^gen'), '^old'] },
        doNotFollow: { path: regExp('^vendor') },
      },
    };
    expect(projectExcludePaths({ precedence: undefined, config: project })).toEqual([
      '^gen',
      '^old',
    ]);
    expect(
      projectExcludePaths({
        precedence: undefined,
        config: { options: { exclude: regExp('^dist') } },
      }),
    ).toEqual(['^dist']);
    const revived = { options: { doNotFollow: [/^vendor/u, /^lib/u] } };
    expect(layered(['project'], revived).options?.doNotFollow).toEqual({
      path: 'node_modules|^vendor|^lib',
    });
  });

  it('keeps every option nitpicker sets in its config or on the command line', async () => {
    vi.stubEnv(TYPESCRIPT_CONFIG_ENVIRONMENT, path.join(PACKAGE_ROOT, 'package.json'));
    const { default: policy } =
      await import('../../../preset/dependency-graph/dependency-cruiser.config.mts');
    const entrySource = readFileSync(
      path.join(import.meta.dirname, '../graph-entry/cli-steps.mts'),
      'utf8',
    );
    const flags = [...entrySource.matchAll(/\{ (\w+): request\.\w+ \}|^ {4}(outputType): /gmu)].map(
      ([, requested, fixed]) => requested ?? fixed ?? '',
    );
    const set = [
      ...Object.keys(policy.options).filter((key) => !MERGED_OPTIONS.has(key)),
      ...flags,
    ];
    expect(flags.toSorted()).toEqual(['exclude', 'includeOnly', 'outputType']);
    expect(set.filter((option) => !isDependencyCruiserOwnedOption(option))).toEqual([]);
  });
});

describe('a layer that adds no options', () => {
  const LAYER = { precedence: undefined, config: { allowed: [{ from: {}, to: {} }] } };

  it('adds neither followed paths nor resolver options, and no severity of allowed rules', () => {
    expect(layeredDependencyCruiserConfig({}, LAYER)).toEqual({
      ...EMPTY_RULES,
      allowed: [{ from: {}, to: {} }],
      options: {},
    });
  });

  it('keeps the dependency types that are not followed without a path', () => {
    const policy = { options: { doNotFollow: { dependencyTypes: ['npm'] } } };

    expect(layeredDependencyCruiserConfig(policy, { precedence: undefined, config: {} })).toEqual({
      ...EMPTY_RULES,
      options: { doNotFollow: { dependencyTypes: ['npm'] } },
    });
  });

  it('keeps the resolver options of the project when the policy names none', () => {
    const enhancedResolveOptions = { conditionNames: ['import'] };
    const config = { options: { enhancedResolveOptions } };

    expect(layeredDependencyCruiserConfig({}, { precedence: undefined, config })).toEqual({
      ...EMPTY_RULES,
      options: { enhancedResolveOptions },
    });
  });
});
