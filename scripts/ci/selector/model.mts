import path from 'node:path';
import { TEST_FILE, gateCandidatesOf, suiteFlag } from '../../test-shards/e2e-gates.mts';
import { appendAll, addToGroup } from '../../../shared/lists/lists.mts';
import {
  CODE_FILE,
  type ComputedImportReview,
  type Graph,
  LOADED_GLOB,
  type Reader,
  buildGraph,
} from '../graph/import-graph.mts';
import {
  type Areas,
  type Language,
  LANGUAGES,
  type LanguageGate,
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
  /** Like index, for the end-to-end tests, with the edges of other languages' gates left out. */
  readonly suiteIndex: ReadonlyMap<string, readonly string[]>;
  readonly runAllFiles: ReadonlySet<string>;
  /** The nodes of the globs that reviewed loaders can load from. */
  readonly loadedGlobs: readonly string[];
};

const SCANNED_DIRECTORY = /^(?:core|shared|languages|scripts|evals)\//u;
const FIXTURE_DIRECTORY = /(?:^|\/)fixtures\//u;
const TEST_CONFIGURATION = 'vitest.config.mts';

const FIXTURE_PROJECT = /^.*?(?:^|\/)fixtures\/[^/]+\//gu;

function isScanned(file: string): boolean {
  return (
    file === TEST_CONFIGURATION ||
    (CODE_FILE.test(file) && SCANNED_DIRECTORY.test(file) && !FIXTURE_DIRECTORY.test(file))
  );
}

/**
 * The files whose imports are scanned: the scanned directories except fixtures, plus the fixture
 * projects that hold a test file Vitest runs, whose tests reach their own sources.
 */
export function scannedFiles(repoFiles: readonly string[]): string[] {
  const testedProjects = new Set(
    repoFiles
      .filter((file) => TEST_FILE.test(file) && FIXTURE_DIRECTORY.test(file))
      .flatMap((file) => [...file.matchAll(FIXTURE_PROJECT)].map(([project]) => project)),
  );
  return repoFiles.filter(
    (file) =>
      isScanned(file) ||
      (CODE_FILE.test(file) &&
        SCANNED_DIRECTORY.test(file) &&
        [...testedProjects].some((project) => file.startsWith(project))),
  );
}

/** The directories above a file, nearest first: `a/b/c.ts` has `a/b` and `a`. */
export function ancestors(file: string): string[] {
  const found: string[] = [];
  const directory = path.posix.dirname(file);
  const segments = directory === '.' ? [] : directory.split('/');
  for (const position of segments.keys()) {
    found.push(segments.slice(0, segments.length - position).join('/'));
  }
  return found;
}

type Follows = (from: string, to: string) => boolean;

const NO_IMPORTS: ReadonlySet<string> = new Set();

function importsOf(graph: Graph, node: string): ReadonlySet<string> {
  return graph.get(node) ?? NO_IMPORTS;
}

function reachable(graph: Graph, start: string, follows?: Follows): Map<string, string> {
  const parents = new Map<string, string>([[start, start]]);
  const pending = [start];
  for (const node of pending) {
    const fresh = [...importsOf(graph, node)].filter(
      (target) => !parents.has(target) && (follows?.(node, target) ?? true),
    );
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
  for (const file of pending) {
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

function gatedEdgeKey(from: string, to: string): string {
  return JSON.stringify([from, to]);
}

type GateContext = Pick<Model, 'graph' | 'suites' | 'closures'>;

function closedEdges(
  test: string,
  gates: readonly LanguageGate[],
  model: GateContext,
): Set<string> {
  const own = new Set(LANGUAGES.filter((language) => model.suites[language].has(test)));
  const imports = [...importsOf(model.graph, test)];
  return new Set(
    gates
      .filter(
        (gate) =>
          !(
            gate.suites.some((suite) => own.has(suite)) ||
            imports.some((file) => file.startsWith(gate.language))
          ),
      )
      .flatMap((gate) => gate.edges.map(({ from, to }) => gatedEdgeKey(from, to))),
  );
}

function suiteClosures(
  model: GateContext,
  gates: readonly LanguageGate[],
): Map<string, ReadonlyMap<string, string>> {
  const tests = new Set(LANGUAGES.flatMap((language) => [...model.suites[language]]));
  return new Map(
    [...model.closures]
      .filter(([test]) => tests.has(test))
      .map(([test, closure]) => {
        const closed = closedEdges(test, gates, model);
        return [
          test,
          closed.size === 0
            ? closure
            : reachable(model.graph, test, (from, to) => !closed.has(gatedEdgeKey(from, to))),
        ];
      }),
  );
}

function validateGates(gates: readonly LanguageGate[]): void {
  for (const gate of gates) {
    const outside = gate.edges.find(({ to }) => !to.startsWith(gate.language));
    if (gate.suites.length === 0 || gate.edges.length === 0 || outside !== undefined) {
      throw new Error(
        `the gate of ${gate.language} needs suites and edges whose imports are under it`,
      );
    }
  }
}

function validatedAreas(areas: Areas): {
  readonly reviews: readonly ComputedImportReview[];
  readonly gates: readonly LanguageGate[];
} {
  validateRules(areas.rules);
  const reviews = areas.computedImports ?? [];
  validateReviews(reviews);
  const gates = areas.languageGates ?? [];
  validateGates(gates);
  return { reviews, gates };
}

/**
 * Reads the checkout once: the dependency graph of its scanned files, with the setup files wired
 * into the suites that load them, and for every test the closure of what it depends on. A model
 * is not cached; build one and pass it on when several questions are asked of the same checkout.
 */
export function createModel(repoFiles: readonly string[], options: Options): Model {
  const read = options.read ?? readFromDisk;
  const areas = options.areas ?? loadAreas();
  const { reviews, gates } = validatedAreas(areas);
  const files = new Set(repoFiles);
  const imports = buildGraph(repoFiles, scannedFiles(repoFiles), { read, reviews });
  const tests = repoFiles.filter((file) => TEST_FILE.test(file)).toSorted();
  const suites = suitesOf(tests, read, files);
  const graph = withSetupFiles(imports, areas.setupFiles, suites);
  const closures = new Map(tests.map((test) => [test, reachable(graph, test)]));
  const index = testsByNode(closures);
  const suiteIndex = testsByNode(suiteClosures({ graph, suites, closures }, gates));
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
    suiteIndex,
    runAllFiles: runAllClosure(graph, areas),
    loadedGlobs: [...index.keys()].filter((node) => node.startsWith(LOADED_GLOB)),
  };
}

/** The dependency set of a test in a model, with deleted-path nodes; empty for a name that is no test. */
export function dependenciesIn(model: Model, test: string): ReadonlySet<string> {
  return new Set(model.closures.get(test)?.keys());
}
