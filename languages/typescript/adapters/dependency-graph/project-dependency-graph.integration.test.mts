import { globSync, readdirSync, rmSync } from 'node:fs';
import path from 'node:path';
import { Worker } from 'node:worker_threads';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import { SHARED_BUILD_DIRECTORY_ENVIRONMENT } from '../../../../core/tooling/build-once/build-once.mts';
import { PACKAGE_ROOT } from '../../../../core/tooling/tool-resolution.mts';
import { EXCLUDED_PATH_PATTERN } from '../../preset/layout.mts';
import { fieldOf, listOf, parseJson, textOf } from '../../../../shared/values/readers.mts';
import { writeFileTree } from '../test-support/file-tree.mts';
import { realDirectoryMaker } from '../test-support/temporary-roots.mts';
import {
  type CruiseReport,
  loadDependencyGraph,
  loadGraphReport,
} from './project-dependency-graph.mts';

const ALL_SOURCES = ['src/a.ts', 'src/b.ts', 'src/leaky.ts', 'test/a.test.ts', 'test/fixture.ts'];
const temporaryDirectory = realDirectoryMaker(afterEach);

afterEach(() => {
  vi.unstubAllEnvs();
});

function projectWith(files: Record<string, string>): string {
  const root = temporaryDirectory('nitpicker-project-graph-');
  writeFileTree(root, files);
  return root;
}

function project() {
  return projectWith({
    'package.json': '{"name":"p","type":"module"}\n',
    'src/a.ts': "import { b } from './b';\nexport const a = b;\n",
    'src/b.ts': 'export const b = 1;\n',
    'src/leaky.ts': "import { fixture } from '../test/fixture';\nexport const leaky = fixture;\n",
    'test/fixture.ts': 'export const fixture = 1;\n',
    'test/a.test.ts': "import { a } from '../src/a';\nexport const t = a;\n",
  });
}

function componentProject() {
  return projectWith({
    'package.json': '{"name":"p","type":"module"}\n',
    'src/alpha/index.ts': "export { inner } from './inner';\n",
    'src/alpha/inner.ts': 'export const inner = 1;\n',
    'src/beta/index.ts': "export { beta } from './beta';\n",
    'src/beta/beta.ts':
      "import { inner } from '../alpha/inner';\nimport { fixture } from '../../test/fixture';\nexport const beta = inner + fixture;\n",
    'test/fixture.ts': 'export const fixture = 1;\n',
    'test/beta.test.ts': "import { beta } from '../src/beta';\nexport const t = beta;\n",
  });
}

function requestFor(
  root: string,
  overrides: { patterns?: string[]; includeOnly?: string; configRelativePath?: string } = {},
) {
  return {
    projectRoot: root,
    policyRoot: PACKAGE_ROOT,
    liveProjectRoot: PACKAGE_ROOT,
    patterns: ['src', 'test'],
    exclude: EXCLUDED_PATH_PATTERN,
    ...overrides,
  };
}

const CRUISE_IN_WORKER = `
const { parentPort, workerData } = require('node:worker_threads');
const gate = new Int32Array(workerData.gate);
const arrive = () => {
  Atomics.add(gate, 0, 1);
  Atomics.notify(gate, 0);
};
import(workerData.module).catch((error) => {
  arrive();

  throw error;
}).then(async ({ loadDependencyGraph }) => {
  arrive();
  while (Atomics.load(gate, 0) < workerData.count) Atomics.wait(gate, 0, Atomics.load(gate, 0));
  const graph = await loadDependencyGraph(workerData.request);
  parentPort.postMessage(graph.modules.map((module) => module.source).sort());
});
`;

function cruiseTogether(requests: readonly ReturnType<typeof requestFor>[]): Promise<unknown[]> {
  const gate = new SharedArrayBuffer(4);
  const module = new URL('project-dependency-graph.mts', import.meta.url).href;
  return Promise.all(
    requests.map(
      (request) =>
        new Promise<unknown>((resolve, reject) => {
          const workerData = { module, gate, count: requests.length, request };
          const worker = new Worker(CRUISE_IN_WORKER, { eval: true, workerData });
          worker.once('message', resolve);
          worker.once('error', reject);
          worker.once('exit', (code) => {
            reject(new Error(`cruise worker exited with ${String(code)}`));
          });
        }),
    ),
  );
}

function graphFolders(shared: string): string[] {
  return globSync('*/graph.json', { cwd: shared });
}

function placesOf(report: string | undefined, rule: string): string[] {
  const found = listOf(fieldOf(parseJson(report ?? ''), 'findings'));
  const ofRule = found.filter((finding) => fieldOf(finding, 'rule') === rule);
  return [...new Set(ofRule.map((finding) => textOf(fieldOf(finding, 'path'))))];
}

function sources(graph: CruiseReport): string[] {
  return listOf(graph.modules)
    .map((module) => textOf(fieldOf(module, 'source')))
    .sort();
}

describe('loadDependencyGraph', () => {
  it('cruises the roots with the architecture rules and leaves no temporary files', async () => {
    const root = project();

    const graph = await loadDependencyGraph(requestFor(root));

    expect(sources(graph)).toEqual(ALL_SOURCES);
    expect(
      listOf(graph.summary?.violations).map((violation) =>
        fieldOf(fieldOf(violation, 'rule'), 'name'),
      ),
    ).toEqual(['no-production-to-test']);
    expect(readdirSync(root).filter((name) => name.startsWith('.nitpicker-'))).toEqual([]);
  });

  it('cruises a project with an option only TypeScript 7 knows', async () => {
    const root = project();
    writeFileTree(root, {
      'base.json': '{ "compilerOptions": { "checkers": 4, "target": "es2026" } }',
      'tsconfig.json':
        '{ "extends": "./base.json", "files": [], "references": [{ "path": "./sub" }] }',
    });

    expect(sources(await loadDependencyGraph(requestFor(root)))).toEqual(ALL_SOURCES);
  });

  describe('with two cruises of one root in the same process', () => {
    let root: string;
    let graphs: unknown[];

    beforeAll(async () => {
      root = project();
      graphs = await cruiseTogether([requestFor(root), requestFor(root, { patterns: ['src'] })]);
    });

    it('runs them at once', () => {
      expect(graphs).toEqual([
        ALL_SOURCES,
        ['src/a.ts', 'src/b.ts', 'src/leaky.ts', 'test/fixture.ts'],
      ]);
      expect(readdirSync(root).filter((name) => name.startsWith('.nitpicker-'))).toEqual([]);
    });
  });

  it('cruises once per side and serves every later request from the shared directory', async () => {
    const root = project();
    const shared = temporaryDirectory('nitpicker-shared-graph-');
    vi.stubEnv(SHARED_BUILD_DIRECTORY_ENVIRONMENT, shared);

    const first = await loadDependencyGraph(requestFor(root));
    rmSync(path.join(root, 'src/b.ts'));
    const second = await loadDependencyGraph(requestFor(root));

    expect(second).toEqual(first);
    expect(sources(second)).toEqual(ALL_SOURCES);
    expect(graphFolders(shared)).toHaveLength(1);
  });

  it('keeps graphs of different roots, filters and snapshots apart', async () => {
    const root = project();
    const other = project();
    const shared = temporaryDirectory('nitpicker-shared-graph-');
    vi.stubEnv(SHARED_BUILD_DIRECTORY_ENVIRONMENT, shared);

    const sourceOnly = await loadDependencyGraph(requestFor(root, { patterns: ['src'] }));
    const filtered = await loadDependencyGraph(requestFor(root, { includeOnly: '^src/' }));
    await loadDependencyGraph(requestFor(other));

    expect(sources(sourceOnly)).toEqual([
      'src/a.ts',
      'src/b.ts',
      'src/leaky.ts',
      'test/fixture.ts',
    ]);
    expect(sources(filtered)).toEqual(['src/a.ts', 'src/b.ts', 'src/leaky.ts']);
    expect(graphFolders(shared)).toHaveLength(3);
  });

  it('cruises directly when no shared directory is configured', async () => {
    const root = project();

    const first = await loadDependencyGraph(requestFor(root));
    rmSync(path.join(root, 'src/b.ts'));
    const second = await loadDependencyGraph(requestFor(root));

    expect(sources(first)).toEqual(ALL_SOURCES);
    expect(sources(second)).toEqual([
      './b',
      'src/a.ts',
      'src/leaky.ts',
      'test/a.test.ts',
      'test/fixture.ts',
    ]);
  });

  it('rejects a policy config outside the policy root', async () => {
    await expect(
      loadDependencyGraph(requestFor(project(), { configRelativePath: '../outside.mjs' })),
    ).rejects.toThrow('Policy path must stay within the policy root');
  });

  it('exits with the cruiser diagnostic when its output is not a graph', async () => {
    await expect(loadDependencyGraph(requestFor(project(), { includeOnly: '(' }))).rejects.toThrow(
      /^dependency-cruiser exited with 1: .*run very slowly/,
    );
  });

  it('gives coupling and entry points the same result on a source-only and a source-and-test graph', async () => {
    const root = componentProject();
    const sourceOnly = requestFor(root, { patterns: ['src'] });
    const withTests = requestFor(root, { patterns: ['src', 'test'] });

    expect(sources(await loadDependencyGraph(sourceOnly))).toEqual([
      'src/alpha/index.ts',
      'src/alpha/inner.ts',
      'src/beta/beta.ts',
      'src/beta/index.ts',
      'test/fixture.ts',
    ]);
    expect(sources(await loadDependencyGraph(withTests))).toEqual([
      'src/alpha/index.ts',
      'src/alpha/inner.ts',
      'src/beta/beta.ts',
      'src/beta/index.ts',
      'test/beta.test.ts',
      'test/fixture.ts',
    ]);
    const [coupling, entryPoints] = await Promise.all(
      ['coupling', 'entry-points'].map((analyzer) => loadGraphReport(withTests, analyzer)),
    );
    expect(coupling).toBe(await loadGraphReport(sourceOnly, 'coupling'));
    expect(entryPoints).toBe(await loadGraphReport(sourceOnly, 'entry-points'));
    expect(placesOf(coupling, 'module-coupling')).toEqual([
      'src/alpha/index.ts',
      'src/alpha/inner.ts',
      'src/beta/beta.ts',
      'src/beta/index.ts',
    ]);
    expect(placesOf(entryPoints, 'public-alternative-bypass')).toEqual(['src/beta/beta.ts']);
  });
});
