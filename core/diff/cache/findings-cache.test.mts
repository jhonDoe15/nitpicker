import { mkdirSync, readdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { cacheKey, createFindingsCache, resolveCacheDirectory } from './findings-cache.mts';
import { runBaseWithCache } from './entries/run-with-cache.mts';
import type { AnalyzerReport } from '../../../shared/values/findings.mts';
import { fieldOf, textOf } from '../../../shared/values/readers.mts';
import { useGitFixtures } from '../git/test-support/git-repository.mts';

const fixtures = useGitFixtures();

function temporaryRoot(): string {
  return fixtures.temporaryRoot('nitpicker-findings-cache-');
}

function namesOf(list: readonly unknown[]): string[] {
  return list.map((item) => textOf(fieldOf(item, 'name')));
}

const analyzer = { name: 'a', version: '1', configurationHash: 'h' };
const ENGINE = { NITPICKER_ENGINE: process.execPath };
const key = { mergeBaseSha: 'abc', projectRelativePath: '.', analyzer, environment: ENGINE };
const finding = {
  tool: 'a',
  rule: 'r',
  path: 'x.ts',
  identity: 'i',
  message: 'm',
  classification: 'enforceable',
};

describe('cache key', () => {
  it.each([
    ['merge base', { mergeBaseSha: 'def' }],
    ['project path', { projectRelativePath: 'packages/app' }],
    ['analyzer name', { analyzer: { ...analyzer, name: 'b' } }],
    ['tool version', { analyzer: { ...analyzer, version: '2' } }],
    ['head policy hash', { analyzer: { ...analyzer, configurationHash: 'other' } }],
    ['config overrides', { configOverrides: ['base: "x"'] }],
    ['head policy exclude', { headPolicy: { exclude: ['generated/**'] } }],
    ['head policy layout', { headPolicy: { layout: { sourceRoots: ['lib'] } } }],
    ['head policy thresholds', { headPolicy: { thresholds: { crapLimit: 10 } } }],
    ['head policy exceptions', { headPolicy: { exceptions: [{ rule: 'x' }] } }],
    ['legacy inventory path', { analyzer: { ...analyzer, legacyInventory: 'legacy.json' } }],
    ['engine being off or missing', { environment: { NITPICKER_ENGINE: 'off' } }],
    ['typed engine being off', { environment: { ...ENGINE, NITPICKER_TYPED_ENGINE: 'off' } }],
    ['own Java runner', { environment: { ...ENGINE, NITPICKER_JAVA_RUNNER: 'own' } }],
    [
      'structure engine being off',
      { environment: { ...ENGINE, NITPICKER_STRUCTURE_ENGINE: 'off' } },
    ],
    [
      'near-duplicate engine being off',
      { environment: { ...ENGINE, NITPICKER_NEAR_DUPLICATE_ENGINE: 'off' } },
    ],
    [
      'dead-code engine being off',
      { environment: { ...ENGINE, NITPICKER_DEAD_CODE_ENGINE: 'off' } },
    ],
  ])('changes with the %s', (_label, change) => {
    expect(cacheKey({ ...key, ...change })).not.toBe(cacheKey(key));
  });
});

describe('an engine rebuilt during a run', () => {
  it('keeps the findings of the engine before out of the cache', () => {
    const root = temporaryRoot();
    const binary = path.join(root, 'engine');
    writeFileSync(binary, 'before');
    const options = {
      store: undefined,
      directory: path.join(root, 'cache'),
      mergeBaseSha: 'abc',
      projectRelativePath: '.',
      environment: { NITPICKER_ENGINE: binary },
    };
    const running = createFindingsCache(options);

    writeFileSync(binary, 'rebuilt since');

    expect(running.write(analyzer, { findings: [] })).toBe(false);
    expect(createFindingsCache(options).read(analyzer)).toBeUndefined();
  });
});

describe('cache directory', () => {
  it('prefers NITPICKER_CACHE_DIR, then node_modules/.cache/nitpicker, else none', () => {
    const root = temporaryRoot();
    expect(resolveCacheDirectory({ projectRoot: root, environment: {} })).toBeUndefined();
    mkdirSync(path.join(root, 'node_modules'));
    expect(resolveCacheDirectory({ projectRoot: root, environment: {} })).toBe(
      path.join(root, 'node_modules/.cache/nitpicker'),
    );
    expect(
      resolveCacheDirectory({ projectRoot: root, environment: { NITPICKER_CACHE_DIR: 'c' } }),
    ).toBe(path.join(root, 'c'));
  });

  it('keeps a workspace member with hoisted dependencies under the workspace root, by member', () => {
    const root = temporaryRoot();
    mkdirSync(path.join(root, '.git'));
    mkdirSync(path.join(root, 'node_modules'));
    mkdirSync(path.join(root, 'packages/a'), { recursive: true });
    mkdirSync(path.join(root, 'packages/b/node_modules'), { recursive: true });
    const member = (folder: string) =>
      resolveCacheDirectory({ projectRoot: path.join(root, folder), environment: {} });

    expect([member('packages/a'), member('packages/b'), member('.')]).toEqual([
      path.join(root, 'node_modules/.cache/nitpicker/members/packages%2Fa'),
      path.join(root, 'packages/b/node_modules/.cache/nitpicker'),
      path.join(root, 'node_modules/.cache/nitpicker'),
    ]);
  });

  it('looks for no dependencies above the repository', () => {
    const outer = temporaryRoot();
    mkdirSync(path.join(outer, 'node_modules'));
    mkdirSync(path.join(outer, 'repository/.git'), { recursive: true });

    expect(
      resolveCacheDirectory({ projectRoot: path.join(outer, 'repository'), environment: {} }),
    ).toBeUndefined();
  });
});

describe('findings cache', () => {
  it('round-trips a report and treats corrupt entries as misses', () => {
    const directory = path.join(temporaryRoot(), 'cache');
    const cache = createFindingsCache({
      store: undefined,
      directory,
      mergeBaseSha: 'abc',
      projectRelativePath: '.',
    });
    expect(cache.read(analyzer)).toBeUndefined();

    cache.write(analyzer, { findings: [finding] });
    expect(cache.read(analyzer)).toEqual({ findings: [finding] });

    writeFileSync(path.join(directory, readdirSync(directory)[0] ?? ''), '{not json');
    expect(cache.read(analyzer)).toBeUndefined();
  });

  it('keeps the module imports a publisher reported next to its findings', () => {
    const directory = path.join(temporaryRoot(), 'cache');
    const cache = createFindingsCache({
      store: undefined,
      directory,
      mergeBaseSha: 'abc',
      projectRelativePath: '.',
    });
    const report = {
      findings: [finding],
      moduleImports: [{ from: 'src/billing/invoice.ts', to: 'src/invoicing' }],
    };

    cache.write(analyzer, report);

    expect(cache.read(analyzer)).toEqual(report);
  });

  it('only runs uncached analyzers and their dependencies, and never stores errors', async () => {
    const directory = path.join(temporaryRoot(), 'cache');
    const cache = createFindingsCache({
      store: undefined,
      directory,
      mergeBaseSha: 'abc',
      projectRelativePath: '.',
    });
    const cached = { name: 'cached', version: '1', configurationHash: 'h' };
    const fresh = { name: 'fresh', version: '1', configurationHash: 'h', dependencies: ['dep'] };
    const dep = { name: 'dep', version: '1', configurationHash: 'h' };
    const broken = { name: 'broken', version: '1', configurationHash: 'h' };
    const analyzers = [cached, fresh, dep, broken];
    cache.write(cached, { findings: [{ ...finding, tool: 'cached' }] });
    const ran: string[][] = [];
    function run(list: readonly unknown[]) {
      const names = namesOf(list);
      ran.push(names);
      return {
        reports: new Map<string, AnalyzerReport>(
          names.filter((name) => name !== 'broken').map((name) => [name, { findings: [] }]),
        ),
        timings: new Map<string, number | undefined>(),
        toolErrors: names.includes('broken')
          ? [{ tool: 'broken', snapshot: 'base', message: 'boom' }]
          : [],
      };
    }
    const resolveContext = { liveProjectRoot: '.', policyRoot: '.' };

    const result = await runBaseWithCache({ cache, analyzers, run, resolveContext });

    expect(ran).toEqual([['fresh', 'dep', 'broken']]);
    expect(result.reports.get('cached')?.findings).toHaveLength(1);
    expect(cache.read(fresh)).toEqual({ findings: [] });
    expect(cache.read(broken)).toBeUndefined();

    await runBaseWithCache({ cache, analyzers, run, resolveContext });
    expect(ran[1]).toEqual(['broken']);
  });

  it('does not store a report built on a dependency that reported a tool error', async () => {
    const directory = path.join(temporaryRoot(), 'cache');
    const cache = createFindingsCache({
      store: undefined,
      directory,
      mergeBaseSha: 'abc',
      projectRelativePath: '.',
    });
    const coverage = { name: 'coverage', version: '1', configurationHash: 'h' };
    const crap = {
      name: 'crap',
      version: '1',
      configurationHash: 'h',
      dependencies: ['coverage'],
    };
    const testsFailed = { ...finding, tool: 'coverage', classification: 'tool-error' };
    const run = () => ({
      reports: new Map<string, AnalyzerReport>([
        ['coverage', { findings: [testsFailed] }],
        ['crap', { findings: [{ ...finding, tool: 'crap', rule: 'crap-coverage-unknown' }] }],
      ]),
      timings: new Map<string, number | undefined>(),
      toolErrors: [],
    });

    await runBaseWithCache({
      cache,
      analyzers: [coverage, crap],
      run,
      resolveContext: { liveProjectRoot: '.', policyRoot: '.' },
    });

    expect(cache.read(coverage)).toBeUndefined();
    expect(cache.read(crap)).toBeUndefined();
  });
});

describe('checkpoint recovery', () => {
  it('recovers nothing for an analyzer whose key cannot be made', () => {
    const cache = createFindingsCache({
      store: undefined,
      directory: import.meta.dirname,
      mergeBaseSha: 'base',
      projectRelativePath: '',
    });
    const analyzer = {
      name: 'lint',
      resolveConfigurationHash: () => {
        throw new Error('no configuration');
      },
    };

    expect(cache.recover?.(analyzer)).toBeUndefined();
  });

  it('recovers nothing from a checkpoint whose report cannot be read', () => {
    const cache = createFindingsCache({
      store: undefined,
      directory: temporaryRoot(),
      mergeBaseSha: 'base',
      projectRelativePath: '',
    });
    const analyzer = { name: 'lint', version: '1', configurationHash: 'hash' };
    const checkpoint = cache.checkpointOf?.(analyzer);
    writeFileSync(textOf(checkpoint?.file), JSON.stringify({ key: checkpoint?.key }));

    expect(cache.recover?.(analyzer)).toBeUndefined();
  });
});
