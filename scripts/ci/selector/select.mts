import { messageOf } from '../../../shared/values/readers.mts';
import {
  LOADED_GLOB,
  OPAQUE_IMPORT,
  literalCandidates,
  guidePagesRead,
  pathLiterals,
} from '../graph/import-graph.mts';
import { matchesPaths } from '../graph/paths.mts';
import { type Language, type Options, type Rule, byLanguage } from './areas.mts';
import { type Model, ancestors, createModel, scannedFiles } from './model.mts';

export type Selection = {
  readonly mode: 'all' | 'selected';
  readonly reason: string;
  readonly unit: readonly string[];
  readonly e2e: Readonly<Record<Language, readonly string[]>>;
  /** For each selected test: the chain `changed <- importer <- test`, or `rule <id>`. */
  readonly why: Readonly<Record<string, string>>;
};

/** The sources of the checkout, and whether the list of changed paths is known to be whole. */
export type SelectOptions = Options & {
  readonly complete: boolean;
};

type Link = { readonly test: string; readonly node: string; readonly changed: string };

const RULE_PREFIX = 'rule ';
const NO_SPECIFIC_CHANGE = 'any change';

function everything(model: Model | undefined, reason: string): Selection {
  return {
    mode: 'all',
    reason,
    unit: model?.tests ?? [],
    e2e: byLanguage((language) => [...(model?.suites[language] ?? [])].toSorted()),
    why: {},
  };
}

function chain(model: Model, link: Link): string {
  const closure = model.closures.get(link.test);
  const trail = [link.node];
  for (const step of trail) {
    const parent = closure?.get(step);
    if (step !== link.test && parent !== undefined) {
      trail.push(parent);
    }
  }
  const between = trail.filter((step) => step !== link.test && step !== link.changed);
  return [link.changed, ...between, link.test].join(' <- ');
}

function literalReaders(model: Model, deleted: string): string[] {
  return scannedFiles(model.repoFiles).filter(
    (file) =>
      guidePagesRead(file, model.read(file), [deleted]).length > 0 ||
      pathLiterals(file, model.read(file)).some((literal) =>
        literalCandidates(file, literal).includes(deleted),
      ),
  );
}

function namedNodes(model: Model, changed: string): string[] {
  const direct = model.files.has(changed)
    ? [changed]
    : [changed, ...literalReaders(model, changed)];
  const loaded = model.loadedGlobs.filter((node) =>
    matchesPaths(changed, node.slice(LOADED_GLOB.length).split(' ')),
  );
  return direct.concat(loaded, ancestors(changed));
}

type Selected = {
  readonly whyByTest: Map<string, string>;
  readonly reachedThroughSuiteEdges: Set<string>;
};

function selectByRule(selected: Selected, tests: readonly string[], rule: Rule): void {
  for (const test of tests) {
    selected.reachedThroughSuiteEdges.add(test);
    if (!selected.whyByTest.has(test)) {
      selected.whyByTest.set(test, `${RULE_PREFIX}${rule.id}`);
    }
  }
}

function testsOfRule(model: Model, rule: Rule): readonly string[] {
  return rule.suite === undefined
    ? model.tests.filter((test) => matchesPaths(test, rule.tests ?? []))
    : [...model.suites[rule.suite]];
}

function applyRules(model: Model, changed: string, selected: Selected): boolean {
  const matching = model.areas.rules.filter((entry) => matchesPaths(changed, entry.paths));
  for (const rule of matching) {
    selectByRule(selected, testsOfRule(model, rule), rule);
  }
  return matching.length > 0;
}

function applyGraph(model: Model, changed: string, selected: Selected): boolean {
  const named = namedNodes(model, changed);
  const links = named.flatMap((node) =>
    (model.index.get(node) ?? []).map((test) => ({ test, node, changed })),
  );
  for (const link of links) {
    const why = selected.whyByTest.get(link.test);
    if (why === undefined || why.startsWith(RULE_PREFIX)) {
      selected.whyByTest.set(link.test, chain(model, link));
    }
  }
  for (const test of named.flatMap((node) => model.suiteIndex.get(node) ?? [])) {
    selected.reachedThroughSuiteEdges.add(test);
  }
  return links.length > 0;
}

function selectedBy(model: Model, changed: string, selected: Selected): boolean {
  const byRule = applyRules(model, changed, selected);
  const byGraph = applyGraph(model, changed, selected);
  return byRule || byGraph;
}

function runAllReason(model: Model, changed: readonly string[]): string | undefined {
  if (changed.length === 0) {
    return 'no changed file was listed';
  }
  const forced = changed.find(
    (file) => matchesPaths(file, model.areas.runAll) || model.runAllFiles.has(file),
  );
  if (forced !== undefined) {
    return `${forced} configures how every test runs`;
  }
  const opaque = changed.find((file) => model.graph.get(file)?.has(OPAQUE_IMPORT) === true);
  return opaque === undefined ? undefined : `${opaque} imports a module by a computed specifier`;
}

function unexplained(model: Model, file: string): string {
  return model.files.has(file)
    ? `${file} is read by no test and matches no rule`
    : `${file} was deleted and no import or path literal names it`;
}

function opaqueTests(model: Model): Selected {
  const tests = model.index.get(OPAQUE_IMPORT) ?? [];
  return {
    whyByTest: new Map(
      tests.map((test) => [
        test,
        chain(model, { test, node: OPAQUE_IMPORT, changed: NO_SPECIFIC_CHANGE }),
      ]),
    ),
    reachedThroughSuiteEdges: new Set(tests),
  };
}

function selectionOf(model: Model, changed: readonly string[], selected: Selected): Selection {
  const why = Object.fromEntries(
    [...selected.whyByTest].toSorted(([left], [right]) => left.localeCompare(right)),
  );
  const unit = Object.keys(why);
  return {
    mode: 'selected',
    reason: `${String(unit.length)} of ${String(model.tests.length)} test files can be affected by ${String(changed.length)} changed files`,
    unit,
    e2e: byLanguage((language) =>
      unit.filter(
        (test) => model.suites[language].has(test) && selected.reachedThroughSuiteEdges.has(test),
      ),
    ),
    why,
  };
}

/**
 * The tests the changed paths can affect in a model of the checkout. Every choice can only select
 * more tests: an empty list, a path that configures every test, or a changed file with a computed
 * import of no literal prefix (unreviewed, or unclear in test-areas.json) makes every test run, and
 * a test whose closure holds such a file always runs. Rules and the graph both add tests, even for
 * a `none` rule's path (tests naming it in a literal); the graph chain replaces a rule's chain.
 */
export function selectIn(model: Model, changedPaths: readonly string[]): Selection {
  const changed = [...new Set(changedPaths)].toSorted();
  const everyTestReason = runAllReason(model, changed);
  if (everyTestReason !== undefined) {
    return everything(model, everyTestReason);
  }
  const selected = opaqueTests(model);
  for (const file of changed) {
    if (!selectedBy(model, file, selected)) {
      return everything(model, unexplained(model, file));
    }
  }
  return selectionOf(model, changed, selected);
}

function buildOrExplain(repoFiles: readonly string[], options: Options): Model | string {
  try {
    return createModel(repoFiles, options);
  } catch (error) {
    return `the dependency graph could not be built (${messageOf(error)})`;
  }
}

/**
 * Chooses the tests a change can affect from the repository's own dependency graph (relative
 * imports and path literals, graph/import-graph.mts) and the rules of test-areas.json. Anything
 * the graph cannot vouch for makes every test run, so a mistake costs time, never coverage.
 * `repoFiles` is every file after the change, so a changed path not in it was deleted. This builds
 * a model per call; use createModel and selectIn for many calls.
 */
export function select(
  changedPaths: readonly string[],
  repoFiles: readonly string[],
  options: SelectOptions = { complete: true },
): Selection {
  const built = buildOrExplain(repoFiles, options);
  if (typeof built === 'string') {
    return everything(undefined, built);
  }
  if (!options.complete) {
    return everything(built, 'the list of changed files is incomplete');
  }
  return selectIn(built, changedPaths);
}
