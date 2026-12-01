import {
  LOADED_GLOB,
  OPAQUE_IMPORT,
  literalCandidates,
  pathLiterals,
} from '../graph/import-graph.mts';
import { matchesPaths } from '../graph/paths.mts';
import { type Language, type Options, type Rule, byLanguage } from './areas.mts';
import { type Model, ancestors, createModel, isScanned } from './model.mts';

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
  /** False when the list of changed paths may be missing entries. */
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
  return model.repoFiles
    .filter(isScanned)
    .filter((file) =>
      pathLiterals(model.read(file)).some((literal) =>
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

function selectByRule(selected: Map<string, string>, tests: readonly string[], rule: Rule): void {
  for (const test of tests) {
    if (!selected.has(test)) {
      selected.set(test, `${RULE_PREFIX}${rule.id}`);
    }
  }
}

function testsOfRule(model: Model, rule: Rule): readonly string[] {
  return rule.suite === undefined
    ? model.tests.filter((test) => matchesPaths(test, rule.tests ?? []))
    : [...model.suites[rule.suite]];
}

function applyRules(model: Model, changed: string, selected: Map<string, string>): boolean {
  const matching = model.areas.rules.filter((entry) => matchesPaths(changed, entry.paths));
  for (const rule of matching) {
    selectByRule(selected, testsOfRule(model, rule), rule);
  }
  return matching.length > 0;
}

function applyGraph(model: Model, changed: string, selected: Map<string, string>): boolean {
  const links = namedNodes(model, changed).flatMap((node) =>
    (model.index.get(node) ?? []).map((test) => ({ test, node, changed })),
  );
  for (const link of links) {
    if (!selected.has(link.test) || selected.get(link.test)?.startsWith(RULE_PREFIX) === true) {
      selected.set(link.test, chain(model, link));
    }
  }
  return links.length > 0;
}

function selectedBy(model: Model, changed: string, selected: Map<string, string>): boolean {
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

function opaqueTests(model: Model): Map<string, string> {
  return new Map(
    (model.index.get(OPAQUE_IMPORT) ?? []).map((test) => [
      test,
      chain(model, { test, node: OPAQUE_IMPORT, changed: NO_SPECIFIC_CHANGE }),
    ]),
  );
}

function selectionOf(
  model: Model,
  changed: readonly string[],
  selected: ReadonlyMap<string, string>,
): Selection {
  const why = Object.fromEntries(
    [...selected].toSorted(([left], [right]) => left.localeCompare(right)),
  );
  const unit = Object.keys(why);
  return {
    mode: 'selected',
    reason: `${String(unit.length)} of ${String(model.tests.length)} test files can be affected by ${String(changed.length)} changed files`,
    unit,
    e2e: byLanguage((language) => unit.filter((test) => model.suites[language].has(test))),
    why,
  };
}

/**
 * The tests that the changed paths can affect in a model of the checkout. Every choice is
 * conservative and can only select more tests: an empty list, a path that configures how every
 * test runs, or a changed file that imports a module by an expression with no literal prefix
 * (unreviewed, or reviewed as unclear in test-areas.json) and so can reach any file, makes every
 * test run. A test whose closure holds such a file can load any file, so it always runs. A rule
 * and the graph both add their tests (a path matched by a `none` rule still selects the tests that
 * name it in a literal), several matching rules all apply, and a test chain already explained by
 * a rule is replaced by the graph chain without dropping the test.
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
    return `the dependency graph could not be built (${error instanceof Error ? error.message : String(error)})`;
  }
}

/**
 * Chooses the tests a change can affect from the repository's own dependency graph: the relative
 * imports and path literals of every code file (graph/import-graph.mts). A test is selected when a
 * changed path is in its dependency closure, or when a rule of test-areas.json names it. Anything
 * the graph cannot vouch for makes every test run, so a mistake costs time, never coverage.
 * `repoFiles` is every file of the checkout after the change, so a changed path that is not in it
 * was deleted. This builds a model for the call; use createModel and selectIn for many calls.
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
