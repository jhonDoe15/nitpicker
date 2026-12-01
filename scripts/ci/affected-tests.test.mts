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
  unreviewedComputedImports,
} from './affected-tests.mts';
import { OPAQUE_IMPORT } from './graph/import-graph.mts';
import { matchesPaths } from './graph/paths.mts';
import { suiteFlag } from '../test-shards/e2e-gates.mts';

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
  'languages/a/java.e2e.test.mts': `const on = process.env.${suiteFlag('java')} === '1';`,
  'languages/a/python.e2e.test.mts': `const on = process.env.${suiteFlag('python')} === '1';`,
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

  describe('with reviewed computed imports', () => {
    const files: Readonly<Record<string, string>> = {
      ...FIXTURE,
      'core/project.mts': 'await import(configPath);',
      'core/project.test.mts': "import './project.mts';",
      'core/registry.mts': 'await import(entryOf(name));',
      'core/registry.test.mts': "import './registry.mts';",
      'core/presets/one.mts': "import '../preset-helper.mts';",
      'core/preset-helper.mts': '',
      'core/unsure.mts': 'await import(somewhere);',
      'core/unsure.test.mts': "import './unsure.mts';",
    };
    const areas: Areas = {
      ...AREAS,
      computedImports: [
        {
          file: 'core/project.mts',
          kind: 'project-files',
          calls: ['import(configPath)'],
          reason: 'the checked project config',
        },
        {
          file: 'core/registry.mts',
          kind: 'repo-files',
          calls: ['import(entryOf(name))'],
          loads: ['core/presets/**'],
          reason: 'a preset by name',
        },
        {
          file: 'core/unsure.mts',
          kind: 'unclear',
          calls: ['import(somewhere)'],
          reason: 'unknown',
        },
      ],
    };
    const pick = (changed: readonly string[], names = Object.keys(files)) =>
      select(changed, names, { areas, read: (file) => files[file] ?? '' });

    it('adds no edge for a project loader, edges to the globs of a repository loader, and keeps an unclear one opaque', () => {
      expect(pick(['core/leaf.mts']).unit).toEqual(['core/top.test.mts', 'core/unsure.test.mts']);
      expect(pick(['core/preset-helper.mts']).unit).toEqual([
        'core/registry.test.mts',
        'core/unsure.test.mts',
      ]);
      expect(pick(['core/project.mts']).unit).toEqual([
        'core/project.test.mts',
        'core/unsure.test.mts',
      ]);
      expect(pick(['core/unsure.mts']).mode).toBe('all');
    });

    it('selects the tests of a repository loader when a file its glob matches is deleted', () => {
      const names = Object.keys(files).filter((file) => file !== 'core/presets/one.mts');

      expect(pick(['core/presets/one.mts'], names).unit).toEqual([
        'core/registry.test.mts',
        'core/unsure.test.mts',
      ]);
    });

    it('keeps the bias for a call that the review does not list', () => {
      const changedCall: Readonly<Record<string, string>> = {
        ...files,
        'core/project.mts': 'await import(otherPath);',
      };

      expect(
        select(['core/leaf.mts'], Object.keys(changedCall), {
          areas,
          read: (file) => changedCall[file] ?? '',
        }).unit,
      ).toContain('core/project.test.mts');
    });

    it('names unlisted calls by file and line, and listed calls that no longer occur', () => {
      const changedCall: Readonly<Record<string, string>> = {
        ...files,
        'core/project.mts': '\nawait import(otherPath);',
      };

      expect(
        unreviewedComputedImports(Object.keys(changedCall), {
          areas,
          read: (file) => changedCall[file] ?? '',
        }),
      ).toEqual({
        unlisted: ['core/project.mts:2 import(otherPath)'],
        stale: ['core/project.mts import(configPath)'],
      });
    });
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

  it('has every computed import() and require() reviewed in test-areas.json, and no stale review', () => {
    // A new loader must be classified before it can change which tests run: see computedImports.
    expect(unreviewedComputedImports(files)).toEqual({ unlisted: [], stale: [] });
  });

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
