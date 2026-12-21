import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { OPAQUE_IMPORT } from './graph/import-graph.mts';
import { matchesPaths } from './graph/paths.mts';
import { type Areas, type LanguageGate, loadAreas } from './selector/areas.mts';
import { staleGatesIn, unaccountedIn, unreviewedIn } from './selector/audit.mts';
import { ancestors, createModel } from './selector/model.mts';
import { random, tracked } from './selector/sampling.mts';
import { type Selection, select, selectIn } from './selector/select.mts';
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

const NO_E2E = { java: [], kotlin: [], python: [], go: [], rust: [] };

function selectedOf(unit: readonly string[], why: Readonly<Record<string, string>>): Selection {
  return {
    mode: 'selected',
    reason: `${String(unit.length)} of 7 test files can be affected by 1 changed files`,
    unit,
    e2e: NO_E2E,
    why,
  };
}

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
  'core/loader.mts': `await import(\`./plugins/\${name}.mjs\`);`,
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

  it('follows the imports of a test inside a fixture project to the sources of that project', () => {
    const files = {
      ...FIXTURE,
      'core/fixtures/app/test/wiring.test.mjs': "import { main } from '../src/main.mjs';",
      'core/fixtures/app/src/main.mjs': "import './pad.cjs';",
      'core/fixtures/app/src/pad.cjs': '',
    };
    expect(selectFrom(['core/fixtures/app/src/pad.cjs'], files).unit).toEqual([
      'core/fixtures/app/test/wiring.test.mjs',
    ]);
  });

  it('selects a changed test by itself', () => {
    expect(selectFrom(['core/other.test.mts']).unit).toEqual(['core/other.test.mts']);
  });

  it('selects tests that read a file or a folder by path literal, and not for production code', () => {
    expect(selectFrom(['core/fixtures/data.json']).unit).toEqual(['core/reads.test.mts']);
    expect(selectFrom(['core/dir/inside/file.txt']).unit).toEqual(['core/reads.test.mts']);
  });

  it('adds the tests that a rule names, and treats the other kinds of rule as covered', () => {
    expect(selectFrom(['evals/data/case.json'])).toEqual(
      selectedOf(['evals/one.test.mts'], { 'evals/one.test.mts': 'rule evals' }),
    );
    expect(selectFrom(['constraints.txt']).e2e.python).toEqual(['languages/a/python.e2e.test.mts']);
    expect(selectFrom(['docs/guide.md'])).toEqual(selectedOf([], {}));
    expect(selectFrom(['engine/src/lib.rs'])).toEqual(selectedOf([], {}));
  });

  it('names a test once when a rule names it for two changed files', () => {
    expect(selectFrom(['evals/data/case.json', 'evals/data/new.json'])).toEqual({
      ...selectedOf(['evals/one.test.mts'], { 'evals/one.test.mts': 'rule evals' }),
      reason: '1 of 7 test files can be affected by 2 changed files',
    });
  });

  it('splits the selection by end-to-end suite', () => {
    const selection = selectFrom(['languages/a/java.e2e.test.mts', 'core/leaf.mts']);

    expect(selection.unit).toEqual(['core/top.test.mts', 'languages/a/java.e2e.test.mts']);
    expect(selection.e2e).toEqual({
      java: ['languages/a/java.e2e.test.mts'],
      kotlin: [],
      python: [],
      go: [],
      rust: [],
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

  describe('with a language gate', () => {
    const gated: Readonly<Record<string, string>> = {
      ...FIXTURE,
      'core/table.mts': "import '../languages/j/entry.mts';",
      'languages/j/entry.mts': '',
      'languages/a/python.e2e.test.mts': `import '../../core/table.mts';\n${FIXTURE['languages/a/python.e2e.test.mts'] ?? ''}`,
      'languages/a/java.e2e.test.mts': `import '../../core/table.mts';\n${FIXTURE['languages/a/java.e2e.test.mts'] ?? ''}`,
      'languages/a/mixed.e2e.test.mts': `import '../../core/table.mts';\nimport '../j/entry.mts';\nconst on = process.env.${suiteFlag('python')} === '1';`,
    };
    const gate: LanguageGate = {
      language: 'languages/j/',
      suites: ['java'],
      edges: [{ from: 'core/table.mts', to: 'languages/j/entry.mts' }],
      reason: 'j only for java',
    };
    const areas: Areas = { ...AREAS, languageGates: [gate] };

    function gatedSelection(changed: string): Selection {
      return select([changed], Object.keys(gated), {
        areas,
        complete: true,
        read: (file) => gated[file] ?? '',
      });
    }

    it('keeps a gated edge for unit tests and its own suites, and for a test that imports the language itself', () => {
      const selection = gatedSelection('languages/j/entry.mts');

      expect(selection.unit).toEqual([
        'languages/a/java.e2e.test.mts',
        'languages/a/mixed.e2e.test.mts',
        'languages/a/python.e2e.test.mts',
      ]);
      expect(selection.e2e.java).toEqual(['languages/a/java.e2e.test.mts']);
      expect(selection.e2e.python).toEqual(['languages/a/mixed.e2e.test.mts']);
    });

    it('selects every suite for a change to the gated importer itself', () => {
      expect(gatedSelection('core/table.mts').e2e.python).toEqual([
        'languages/a/mixed.e2e.test.mts',
        'languages/a/python.e2e.test.mts',
      ]);
    });

    it('names a gated edge that is no import, and refuses one outside its language', () => {
      const model = createModel(Object.keys(gated), {
        areas: {
          ...areas,
          languageGates: [
            { ...gate, edges: [{ from: 'core/leaf.mts', to: 'languages/j/entry.mts' }] },
          ],
        },
        read: (file) => gated[file] ?? '',
      });

      expect(staleGatesIn(model)).toEqual(['core/leaf.mts -> languages/j/entry.mts']);
      expect(gatedSelectionWith({ from: 'core/table.mts', to: 'core/leaf.mts' }).reason).toBe(
        'the dependency graph could not be built (the gate of languages/j/ needs suites and edges whose imports are under it)',
      );
    });

    function gatedSelectionWith(edge: { from: string; to: string }): Selection {
      return select(['core/leaf.mts'], Object.keys(gated), {
        areas: { ...areas, languageGates: [{ ...gate, edges: [edge] }] },
        complete: true,
        read: (file) => gated[file] ?? '',
      });
    }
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
      select(changed, names, { areas, complete: true, read: (file) => files[file] ?? '' });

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
          complete: true,
          read: (file) => changedCall[file] ?? '',
        }).unit,
      ).toEqual(['core/project.test.mts', 'core/top.test.mts', 'core/unsure.test.mts']);
    });

    it('names unlisted calls by file and line, and listed calls that no longer occur', () => {
      const changedCall: Readonly<Record<string, string>> = {
        ...files,
        'core/project.mts': '\nawait import(otherPath);',
      };

      expect(
        unreviewedIn(
          createModel(Object.keys(changedCall), { areas, read: (file) => changedCall[file] ?? '' }),
        ),
      ).toEqual({
        unlisted: ['core/project.mts:2 import(otherPath)'],
        stale: ['core/project.mts import(configPath)'],
      });
    });

    it('names every computed call when test-areas.json reviews none', () => {
      const model = createModel(Object.keys(files), {
        areas: AREAS,
        read: (file) => files[file] ?? '',
      });

      expect(unreviewedIn(model)).toEqual({
        unlisted: [
          'core/project.mts:1 import(configPath)',
          'core/registry.mts:1 import(entryOf(name))',
          'core/unsure.mts:1 import(somewhere)',
        ],
        stale: [],
      });
    });
  });

  describe('runs every test when', () => {
    it('a changed path is in the run-everything list', () => {
      expect(selectFrom(['package.json', 'core/leaf.mts']).mode).toBe('all');
      expect(selectFrom(['.github/workflows/typescript.yml']).mode).toBe('all');
    });

    it('a changed path is in the import closure of the test runner configuration', () => {
      const selection = selectFrom(['scripts/config-helper.mts']);

      expect(selection.mode).toBe('all');
      expect(selection.reason).toBe('scripts/config-helper.mts configures how every test runs');
      expect(selection.unit).toHaveLength(7);
    });

    it('a changed path is read by no test and matches no rule', () => {
      const selection = selectFrom(['orphan/script.sh']);

      expect(selection.mode).toBe('all');
      expect(selection.reason).toBe('orphan/script.sh is read by no test and matches no rule');
    });

    it('a deleted path is named by no import and no literal', () => {
      const { 'core/unrelated.mts': _gone, ...without } = FIXTURE;
      const files = { ...without, 'core/other.test.mts': '' };

      expect(selectFrom(['core/unrelated.mts'], files).mode).toBe('all');
    });

    it('the graph cannot be built', () => {
      const selection = selectFrom(['core/leaf.mts'], FIXTURE, { throwing: true });

      expect(selection.mode).toBe('all');
      expect(selection.reason).toBe('the dependency graph could not be built (unreadable)');
    });

    it('the list of changed files is incomplete or empty', () => {
      expect(selectFrom(['core/leaf.mts'], FIXTURE, { complete: false }).mode).toBe('all');
      expect(selectFrom([]).mode).toBe('all');
    });
  });

  describe('keeps a deleted path that something names', () => {
    it('by an import: the importing test runs', () => {
      const { 'core/leaf.mts': _gone, ...files } = FIXTURE;

      expect(selectFrom(['core/leaf.mts'], files)).toEqual(
        selectedOf(['core/top.test.mts'], {
          'core/top.test.mts': 'core/leaf.mts <- core/middle.mts <- core/top.test.mts',
        }),
      );
    });

    it('by a literal: the reading test runs', () => {
      const { 'core/fixtures/data.json': _gone, ...files } = FIXTURE;

      expect(selectFrom(['core/fixtures/data.json'], files)).toEqual(
        selectedOf(['core/reads.test.mts'], {
          'core/reads.test.mts': 'core/fixtures/data.json <- core/reads.test.mts',
        }),
      );
    });
  });
});

const ROOT = path.resolve(import.meta.dirname, '../..');
const SEEDED_ROUNDS = 200;
const SAMPLE_EVERY = 25;

describe('select on this repository', () => {
  const files = tracked(ROOT, process.env);
  const areas = loadAreas();
  const model = createModel(files, {});
  const tests = model.tests;

  function dependencySet(test: string): ReadonlySet<string> {
    return new Set(model.closures.get(test)?.keys());
  }

  function mismatchOf(
    changed: readonly string[],
    closures: ReadonlyMap<string, ReadonlySet<string>>,
  ): string[] {
    const selection = selectIn(model, changed);
    const forced = changed.some(
      (file) =>
        matchesPaths(file, areas.runAll) || selection.reason.startsWith(`${file} configures`),
    );
    const ruled = changed.some((file) =>
      areas.rules.some((rule) => matchesPaths(file, rule.paths)),
    );
    if (selection.mode === 'all') {
      const explained =
        forced ||
        selection.reason.includes('configures how every test runs') ||
        selection.reason.includes('computed specifier');
      return explained ? [] : [`${changed.join(', ')}: ran everything because ${selection.reason}`];
    }
    const expected = tests.filter(
      (test) =>
        closures.get(test)?.has(OPAQUE_IMPORT) === true ||
        changed.some((file) =>
          [file, ...ancestors(file)].some((node) => closures.get(test)?.has(node)),
        ),
    );
    const agrees = selection.unit.join('\n') === expected.join('\n');
    return ruled || agrees
      ? []
      : [
          `${changed.join(', ')}: selected ${selection.unit.join(' ')} instead of ${expected.join(' ')}`,
        ];
  }

  it('has every computed import() and require() reviewed in test-areas.json, and no stale review', () => {
    expect(unreviewedIn(model)).toEqual({ unlisted: [], stale: [] });
  });

  it('has every gated edge of test-areas.json among the imports', () => {
    expect(staleGatesIn(model)).toEqual([]);
  });

  it('has every file reached by a test, named by a rule, or in the run-everything list', () => {
    expect(unaccountedIn(model)).toEqual([]);
  });

  it('selects exactly the tests whose dependency set holds a changed path, for 200 seeded random changes', () => {
    const next = random(20_260_201);
    const nodes = [...new Set(tests.flatMap((test) => [...dependencySet(test)]))]
      .filter((node) => files.includes(node))
      .toSorted();
    const closures = new Map(tests.map((test) => [test, dependencySet(test)]));
    const changeSets = Array.from({ length: SEEDED_ROUNDS }, () => {
      const size = 1 + Math.floor(next() * 3);
      return Array.from({ length: size }, () => nodes[Math.floor(next() * nodes.length)] ?? '');
    });

    expect(changeSets.flatMap((changed) => mismatchOf(changed, closures))).toEqual([]);
  });

  it('selects every test that depends on a path, or runs everything, for a sample of paths of each test', () => {
    const next = random(7);
    const sample = tests.filter((_, position) => position % SAMPLE_EVERY === 0);
    const misses = sample.flatMap((test) => {
      const closure = [...dependencySet(test)].filter((node) => files.includes(node));
      const node = closure[Math.floor(next() * closure.length)] ?? test;
      const selection = selectIn(model, [node]);
      return selection.mode === 'all' || selection.unit.includes(test)
        ? []
        : [`${node} -> ${test}`];
    });

    expect(typeof sample[0]).toBe('string');
    expect(misses).toEqual([]);
  });
});
