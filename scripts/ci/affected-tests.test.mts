import { execFileSync } from 'node:child_process';
import { describe, expect, it } from 'vitest';
import {
  type Areas,
  type Selection,
  dependenciesOf,
  loadAreas,
  select,
  testFilesOf,
  unaccountedFiles,
} from './affected-tests.mts';
import { OPAQUE_IMPORT } from './import-graph.mts';
import { matchesPaths } from './paths.mts';

const AREAS: Areas = {
  runAll: ['package.json', '.github/workflows/**'],
  runAllRoots: ['vitest.config.mts'],
  setupFiles: { 'scripts/setup.mts': ['java'] },
  rules: [
    { id: 'prose', paths: ['docs/**'], none: true, reason: 'prose' },
    { id: 'evals', paths: ['evals/data/**'], tests: ['evals/**/*.test.mts'], reason: 'evals' },
    { id: 'py', paths: ['constraints.txt'], suite: 'python', reason: 'python tools' },
    { id: 'engine', paths: ['engine/**'], workflow: 'engine', reason: 'engine workflow' },
  ],
};

const FIXTURE: Readonly<Record<string, string>> = {
  'vitest.config.mts':
    "import './scripts/config-helper.mts';\nglobalSetup('./scripts/global.mts');",
  'scripts/config-helper.mts': '',
  'scripts/global.mts': '',
  'scripts/setup.mts': "import './setup-helper.mts';",
  'scripts/setup-helper.mts': '',
  'core/leaf.mts': 'export const leaf = 1;',
  'core/middle.mts': "export { leaf } from './leaf.mts';",
  'core/top.test.mts': "import { leaf } from './middle.mts';",
  'core/other.test.mts': "import './unrelated.mts';",
  'core/unrelated.mts': '',
  'core/reads.test.mts':
    "read(join(import.meta.dirname, 'fixtures', 'data.json'));\nread('core/dir/inside');",
  'core/fixtures/data.json': '{}',
  'core/dir/inside/file.txt': 'x',
  'core/prod.mts': "read('core/dir/inside');",
  'core/plugins/one.mts': '',
  'core/loader.mts': 'await import(`./plugins/${name}.mjs`);',
  'core/loader.test.mts': "import './loader.mts';",
  'languages/a/java.e2e.test.mts': "const on = process.env.NITPICKER_JAVA_E2E === '1';",
  'languages/a/python.e2e.test.mts': "const on = process.env.NITPICKER_PYTHON_E2E === '1';",
  'evals/one.test.mts': '',
  'evals/data/case.json': '{}',
  'docs/guide.md': '',
  'engine/src/lib.rs': '',
  'constraints.txt': '',
  'package.json': '{}',
  'orphan/script.sh': '',
};

function selectFrom(
  changed: readonly string[],
  files: Readonly<Record<string, string>> = FIXTURE,
  options: { readonly complete?: boolean; readonly throwing?: boolean } = {},
): Selection {
  const names = Object.keys(files);
  return select(changed, names, {
    areas: AREAS,
    complete: options.complete ?? true,
    read: (file) => {
      if (options.throwing === true) {
        throw new Error('unreadable');
      }
      return files[file] ?? '';
    },
  });
}

describe('select on a small repository', () => {
  it('selects the tests whose imports lead to a changed file, with the chain that explains it', () => {
    const selection = selectFrom(['core/leaf.mts']);

    expect(selection.mode).toBe('selected');
    expect(selection.unit).toEqual(['core/top.test.mts']);
    expect(selection.why['core/top.test.mts']).toBe(
      'core/leaf.mts <- core/middle.mts <- core/top.test.mts',
    );
  });

  it('selects a changed test by itself', () => {
    expect(selectFrom(['core/other.test.mts']).unit).toEqual(['core/other.test.mts']);
  });

  it('selects tests that read a file or a folder by path literal, and not for production code', () => {
    expect(selectFrom(['core/fixtures/data.json']).unit).toEqual(['core/reads.test.mts']);
    expect(selectFrom(['core/dir/inside/file.txt']).unit).toEqual(['core/reads.test.mts']);
  });

  it('adds the tests that a rule names, and treats the other kinds of rule as covered', () => {
    expect(selectFrom(['evals/data/case.json'])).toMatchObject({
      mode: 'selected',
      unit: ['evals/one.test.mts'],
      why: { 'evals/one.test.mts': 'rule evals' },
    });
    expect(selectFrom(['constraints.txt']).e2e.python).toEqual(['languages/a/python.e2e.test.mts']);
    expect(selectFrom(['docs/guide.md'])).toMatchObject({ mode: 'selected', unit: [] });
    expect(selectFrom(['engine/src/lib.rs'])).toMatchObject({ mode: 'selected', unit: [] });
  });

  it('splits the selection by end-to-end suite', () => {
    const selection = selectFrom(['languages/a/java.e2e.test.mts', 'core/leaf.mts']);

    expect(selection.unit).toEqual(['core/top.test.mts', 'languages/a/java.e2e.test.mts']);
    expect(selection.e2e).toEqual({
      java: ['languages/a/java.e2e.test.mts'],
      kotlin: [],
      python: [],
      go: [],
    });
  });

  it('makes a setup file a dependency of the suites that load it, and of no other test', () => {
    const selection = selectFrom(['scripts/setup-helper.mts']);

    expect(selection.unit).toEqual(['languages/a/java.e2e.test.mts']);
    expect(selection.why['languages/a/java.e2e.test.mts']).toBe(
      'scripts/setup-helper.mts <- scripts/setup.mts <- languages/a/java.e2e.test.mts',
    );
  });

  it('selects a test that imports by a computed specifier for every file under the literal prefix', () => {
    expect(selectFrom(['core/plugins/one.mts']).unit).toEqual(['core/loader.test.mts']);
  });

  it('always selects a test whose closure imports by an expression with no prefix, and runs all when such a file changes', () => {
    const files = {
      ...FIXTURE,
      'core/opaque.mts': 'await import(target);',
      'core/opaque.test.mts': "import './opaque.mts';",
    };

    expect(selectFrom(['core/leaf.mts'], files).unit).toEqual([
      'core/opaque.test.mts',
      'core/top.test.mts',
    ]);
    expect(selectFrom(['core/opaque.mts'], files).mode).toBe('all');
  });

  describe('runs every test when', () => {
    it('a changed path is in the run-everything list', () => {
      expect(selectFrom(['package.json', 'core/leaf.mts'])).toMatchObject({ mode: 'all' });
      expect(selectFrom(['.github/workflows/typescript.yml']).mode).toBe('all');
    });

    it('a changed path is in the import closure of the test runner configuration', () => {
      const selection = selectFrom(['scripts/config-helper.mts']);

      expect(selection.mode).toBe('all');
      expect(selection.reason).toContain('scripts/config-helper.mts');
      expect(selection.unit).toHaveLength(7);
    });

    it('a changed path is read by no test and matches no rule', () => {
      const selection = selectFrom(['orphan/script.sh']);

      expect(selection.mode).toBe('all');
      expect(selection.reason).toContain('orphan/script.sh');
    });

    it('a deleted path is named by no import and no literal', () => {
      const { 'core/unrelated.mts': _gone, ...without } = FIXTURE;
      const files = { ...without, 'core/other.test.mts': '' };

      expect(selectFrom(['core/unrelated.mts'], files).mode).toBe('all');
    });

    it('the graph cannot be built', () => {
      const selection = selectFrom(['core/leaf.mts'], FIXTURE, { throwing: true });

      expect(selection.mode).toBe('all');
      expect(selection.reason).toContain('unreadable');
    });

    it('the list of changed files is incomplete or empty', () => {
      expect(selectFrom(['core/leaf.mts'], FIXTURE, { complete: false }).mode).toBe('all');
      expect(selectFrom([]).mode).toBe('all');
    });
  });

  describe('keeps a deleted path that something names', () => {
    it('by an import: the importing test runs', () => {
      const { 'core/leaf.mts': _gone, ...files } = FIXTURE;

      expect(selectFrom(['core/leaf.mts'], files)).toMatchObject({
        mode: 'selected',
        unit: ['core/top.test.mts'],
      });
    });

    it('by a literal: the reading test runs', () => {
      const { 'core/fixtures/data.json': _gone, ...files } = FIXTURE;

      expect(selectFrom(['core/fixtures/data.json'], files)).toMatchObject({
        mode: 'selected',
        unit: ['core/reads.test.mts'],
      });
    });
  });
});

describe('select on this repository', () => {
  const files = execFileSync('git', ['ls-files', '--cached', '--others', '--exclude-standard'], {
    cwd: new URL('../..', import.meta.url),
    encoding: 'utf8',
    maxBuffer: 1 << 28,
  })
    .split('\n')
    .filter(Boolean);
  const areas = loadAreas();
  const tests = testFilesOf(files);

  function random(seed: number): () => number {
    let state = seed;
    return () => {
      state = (state + 0x6d2b79f5) | 0;
      let value = Math.imul(state ^ (state >>> 15), 1 | state);
      value = (value + Math.imul(value ^ (value >>> 7), 61 | value)) ^ value;
      return ((value ^ (value >>> 14)) >>> 0) / 2 ** 32;
    };
  }

  function dependencySet(test: string): ReadonlySet<string> {
    return dependenciesOf(test, files);
  }

  function ancestorsOf(file: string): string[] {
    const found: string[] = [];
    for (let at = file.lastIndexOf('/'); at > 0; at = file.lastIndexOf('/', at - 1)) {
      found.push(file.slice(0, at));
    }
    return found;
  }

  it('has every file reached by a test, named by a rule, or in the run-everything list', () => {
    expect(unaccountedFiles(files)).toEqual([]);
  });

  it('selects exactly the tests whose dependency set holds a changed path, for 200 seeded random changes', () => {
    const next = random(20_260_201);
    const nodes = [...new Set(tests.flatMap((test) => [...dependencySet(test)]))]
      .filter((node) => files.includes(node))
      .toSorted();
    const closures = new Map(tests.map((test) => [test, dependencySet(test)]));
    for (let round = 0; round < 200; round += 1) {
      const size = 1 + Math.floor(next() * 3);
      const changed = Array.from(
        { length: size },
        () => nodes[Math.floor(next() * nodes.length)] ?? '',
      );
      const selection = select(changed, files);
      const forced = changed.some(
        (file) =>
          matchesPaths(file, areas.runAll) || selection.reason.startsWith(`${file} configures`),
      );
      const ruled = changed.some((file) =>
        areas.rules.some((rule) => matchesPaths(file, rule.paths)),
      );
      if (selection.mode === 'all') {
        expect(
          forced ||
            selection.reason.includes('configures how every test runs') ||
            selection.reason.includes('computed specifier'),
        ).toBe(true);
      } else if (!ruled) {
        const expected = tests.filter(
          (test) =>
            closures.get(test)?.has(OPAQUE_IMPORT) === true ||
            changed.some((file) =>
              [file, ...ancestorsOf(file)].some((node) => closures.get(test)?.has(node)),
            ),
        );
        expect(selection.unit, changed.join(', ')).toEqual(expected);
      }
    }
  });

  it('selects every test that depends on a path, or runs everything, for a sample of paths of each test', () => {
    const next = random(7);
    for (const test of tests.filter((_, position) => position % 25 === 0)) {
      const closure = [...dependencySet(test)].filter((node) => files.includes(node));
      const node = closure[Math.floor(next() * closure.length)] ?? test;
      const selection = select([node], files);

      expect(selection.mode === 'all' || selection.unit.includes(test), `${node} -> ${test}`).toBe(
        true,
      );
    }
  });
});
