import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { writeFileTree } from '../../typescript/adapters/test-support/file-tree.mts';
import { graphCheckFindings } from '../../typescript/adapters/test-support/graph-check-findings.mts';

type Edge = readonly [string, string] | readonly [string, string, readonly string[]];

const JAVASCRIPT = { preset: 'javascript' };
const TYPESCRIPT = { preset: 'typescript' };
const TEST = 'test/app.test.js';
const projectRoot = mkdtempSync(path.join(tmpdir(), 'nitpicker-javascript-analyzers-'));

afterAll(() => {
  rmSync(projectRoot, { recursive: true, force: true });
});

function graphOf(edges: readonly Edge[]) {
  const sources = new Set(edges.flatMap(([from, to]) => [from, to]));
  return {
    modules: [...sources].map((source) => ({
      source,
      dependencies: edges
        .filter(([from]) => from === source)
        .map(([, to, types = ['local', 'import']]) => ({ resolved: to, dependencyTypes: types })),
    })),
  };
}

const INTERNAL = 'src/main/greeting/adapters/run.js';
const publicImport: readonly Edge[] = [['src/main/greeting/index.js', INTERNAL, ['export']]];

function bypasses(edges: readonly Edge[], policy: object): readonly string[] {
  const findings = graphCheckFindings(graphOf(edges), 'entry-points', { policy });
  return findings.map(({ path: file, message }) => `${file}: ${message.split('. ')[0] ?? ''}`);
}

describe('entry points of a JavaScript project', () => {
  it('reports a bypass of the entry point that the entry point re-exports', () => {
    expect(bypasses([['src/main/other/use.js', INTERNAL], ...publicImport], JAVASCRIPT)).toEqual([
      `src/main/other/use.js: Import ${INTERNAL} through src/main/greeting/index.js (runtime)`,
    ]);
  });

  it.each(['mjs', 'cjs'])('accepts index.%s as an entry point', (extension) => {
    const edges: readonly Edge[] = [
      ['src/main/other/use.js', INTERNAL],
      [`src/main/greeting/index.${extension}`, INTERNAL, ['export']],
    ];

    expect(bypasses(edges, JAVASCRIPT)).toHaveLength(1);
  });

  it('accepts an import of the entry point, and of a component that has none', () => {
    const edges: readonly Edge[] = [
      ['src/main/other/use.js', 'src/main/greeting/index.js'],
      ['src/main/other/use.js', 'src/main/farewell/run.js'],
    ];

    expect(bypasses([...edges, ...publicImport], JAVASCRIPT)).toEqual([]);
  });

  it('does not see index.js as an entry point of a TypeScript project', () => {
    expect(bypasses([['src/main/other/use.ts', INTERNAL], ...publicImport], TYPESCRIPT)).toEqual(
      [],
    );
  });

  it.each([
    'composition-root.mjs',
    'composition-root.js',
    'composition-root.ts',
    'main.cjs',
    'server.js',
  ])('exempts the composition root %s', (root) => {
    expect(bypasses([[`src/main/${root}`, INTERNAL], ...publicImport], JAVASCRIPT)).toEqual([]);
  });
});

function runtimeOf(text: string, policy: object, edges: readonly Edge[] = []): string[] {
  writeFileTree(projectRoot, { [TEST]: text });
  const { modules } = graphOf(edges);
  const graph = { modules: modules.length > 0 ? modules : [{ source: TEST }] };
  return graphCheckFindings(graph, 'test-runtime', { policy, projectRoot })
    .filter(({ rule }) => rule === 'category-count')
    .map(({ identity }) => identity);
}

describe('test runtime of a JavaScript project', () => {
  it.each(['js', 'mjs', 'cjs', 'ts'])('accepts the app-process bridge in .%s', (extension) => {
    expect(runtimeOf(`spawn('./fixtures/app-process.${extension}')`, JAVASCRIPT)).toEqual([
      'category:subprocess-production-runtime',
    ]);
  });

  it('accepts only the TypeScript bridge in a TypeScript project', () => {
    expect(runtimeOf("spawn('./fixtures/app-process.ts')", TYPESCRIPT)).toEqual([
      'category:subprocess-production-runtime',
    ]);
    expect(runtimeOf("spawn('./fixtures/app-process.js')", TYPESCRIPT)).toEqual([
      'category:no-production-runtime',
    ]);
  });

  it('counts a JavaScript test that imports production code', () => {
    expect(runtimeOf('', JAVASCRIPT, [[TEST, 'src/main/app.js']])).toEqual([
      'category:direct-production-runtime',
    ]);
  });
});
