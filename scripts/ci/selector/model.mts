import { TEST_FILE, gateCandidatesOf, suiteFlag } from '../../test-shards/e2e-gates.mts';
import { appendAll, addToGroup } from '../../../shared/lists/lists.mts';
import {
  CODE_FILE,
  type Graph,
  LOADED_GLOB,
  type Reader,
  buildGraph,
} from '../graph/import-graph.mts';
import {
  type Areas,
  type Language,
  type Options,
  byLanguage,
  loadAreas,
  readFromDisk,
  validateReviews,
  validateRules,
} from './areas.mts';

/** What the selector knows about a checkout: its tests, its dependency graph and their closures. */
export type Model = {
  readonly read: Reader;
  readonly areas: Areas;
  readonly repoFiles: readonly string[];
  readonly files: ReadonlySet<string>;
  readonly graph: Graph;
  readonly tests: readonly string[];
  readonly suites: Readonly<Record<Language, ReadonlySet<string>>>;
  /** Per test: every node of its dependency closure, with the node that led to it. */
  readonly closures: ReadonlyMap<string, ReadonlyMap<string, string>>;
  readonly index: ReadonlyMap<string, readonly string[]>;
  readonly runAllFiles: ReadonlySet<string>;
  /** The nodes of the globs that reviewed loaders can load from. */
  readonly loadedGlobs: readonly string[];
};

const SCANNED_DIRECTORY = /^(?:core|shared|languages|scripts|evals)\//u;
const FIXTURE_DIRECTORY = /(?:^|\/)fixtures\//u;
const TEST_CONFIGURATION = 'vitest.config.mts';

export function isScanned(file: string): boolean {
  return (
    file === TEST_CONFIGURATION ||
    (CODE_FILE.test(file) && SCANNED_DIRECTORY.test(file) && !FIXTURE_DIRECTORY.test(file))
  );
}

/** The directories above a file, nearest first: `a/b/c.ts` has `a/b` and `a`. */
export function ancestors(file: string): string[] {
  const parts = file.split('/').slice(0, -1);
  return parts.map((_, dropped) => parts.slice(0, parts.length - dropped).join('/'));
}

function drain<T>(stack: T[]): Iterable<T> {
  return {
    [Symbol.iterator]: () => ({
      next: (): IteratorResult<T, undefined> => {
        const value = stack.pop();
        return value === undefined ? { done: true, value: undefined } : { done: false, value };
      },
    }),
  };
}

function reachable(graph: Graph, start: string): Map<string, string> {
  const parents = new Map<string, string>([[start, start]]);
  const pending = [start];
  for (const node of drain(pending)) {
    const fresh = [...(graph.get(node) ?? [])].filter((target) => !parents.has(target));
    for (const target of fresh) {
      parents.set(target, node);
    }
    appendAll(pending, fresh);
  }
  return parents;
}

function withSetupFiles(
  graph: Graph,
  setupFiles: Readonly<Record<string, readonly Language[]>>,
  suites: Readonly<Record<Language, ReadonlySet<string>>>,
): Graph {
  const wired = new Map([...graph].map(([file, targets]) => [file, new Set(targets)]));
  for (const [setup, languages] of Object.entries(setupFiles)) {
    for (const test of languages.flatMap((language) => [...suites[language]])) {
      wired.get(test)?.add(setup);
    }
  }
  return wired;
}

function runAllClosure(graph: Graph, areas: Areas): Set<string> {
  const skipped = new Set(Object.keys(areas.setupFiles));
  const found = new Set<string>();
  const pending = areas.runAllRoots.filter((root) => graph.has(root));
  for (const file of drain(pending)) {
    if (!(found.has(file) || skipped.has(file))) {
      found.add(file);
      appendAll(pending, graph.get(file) ?? []);
    }
  }
  return found;
}

function suitesOf(
  tests: readonly string[],
  read: Reader,
  files: ReadonlySet<string>,
): Record<Language, Set<string>> {
  const candidates = gateCandidatesOf(tests, { read, exists: (file) => files.has(file) });
  return byLanguage(
    (language) =>
      new Set(
        candidates
          .filter(({ flags }) => flags.includes(suiteFlag(language)))
          .map(({ file }) => file),
      ),
  );
}

function testsByNode(
  closures: ReadonlyMap<string, ReadonlyMap<string, string>>,
): Map<string, string[]> {
  const index = new Map<string, string[]>();
  for (const [test, closure] of closures) {
    for (const node of closure.keys()) {
      addToGroup(index, node, test);
    }
  }
  return index;
}

/**
 * Reads the checkout once: the dependency graph of its scanned files, with the setup files wired
 * into the suites that load them, and for every test the closure of what it depends on. A model
 * is not cached; build one and pass it on when several questions are asked of the same checkout.
 */
export function createModel(repoFiles: readonly string[], options: Options): Model {
  const read = options.read ?? readFromDisk;
  const areas = options.areas ?? loadAreas();
  validateRules(areas.rules);
  const reviews = areas.computedImports ?? [];
  validateReviews(reviews);
  const files = new Set(repoFiles);
  const imports = buildGraph(repoFiles, repoFiles.filter(isScanned), { read, reviews });
  const tests = repoFiles.filter((file) => TEST_FILE.test(file)).toSorted();
  const suites = suitesOf(tests, read, files);
  const graph = withSetupFiles(imports, areas.setupFiles, suites);
  const closures = new Map(tests.map((test) => [test, reachable(graph, test)]));
  const index = testsByNode(closures);
  return {
    read,
    areas,
    repoFiles,
    files,
    graph,
    tests,
    suites,
    closures,
    index,
    runAllFiles: runAllClosure(graph, areas),
    loadedGlobs: [...index.keys()].filter((node) => node.startsWith(LOADED_GLOB)),
  };
}

/** The dependency set of a test in a model, with deleted-path nodes; empty for a name that is no test. */
export function dependenciesIn(model: Model, test: string): ReadonlySet<string> {
  return new Set(model.closures.get(test)?.keys());
}

/** For the graph invariants in tests: the dependency set of a test, with deleted-path nodes. */
export function dependenciesOf(
  test: string,
  repoFiles: readonly string[],
  options: Options = {},
): ReadonlySet<string> {
  return dependenciesIn(createModel(repoFiles, options), test);
}

export function testFilesOf(
  repoFiles: readonly string[],
  options: Options = {},
): readonly string[] {
  return createModel(repoFiles, options).tests;
}
