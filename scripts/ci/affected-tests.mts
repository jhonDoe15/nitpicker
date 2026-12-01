// Chooses the tests a change can affect from the repository's own dependency graph: the relative
// imports and path literals of every code file (graph/import-graph.mts). A test is selected when a
// changed path is in its dependency closure, or when a rule of test-areas.json names it. Anything
// the graph cannot vouch for makes every test run, so a mistake costs time, never coverage.
//
//   node scripts/ci/affected-tests.mts --base origin/main [--suite unit|java|kotlin|python|go]
//     [--json] [--run] [--changed a,b] [-- <extra npm run arguments>]
import { execFileSync, spawnSync } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { TEST_FILE, gateCandidatesOf, suiteFlag } from '../test-shards/e2e-gates.mts';
import {
  CODE_FILE,
  type ComputedImportReview,
  type Graph,
  LOADED_GLOB,
  OPAQUE_IMPORT,
  type Reader,
  buildGraph,
  dynamicImports,
  literalCandidates,
  pathLiterals,
} from './graph/import-graph.mts';
import { matchesPaths } from './graph/paths.mts';

export const LANGUAGES = ['java', 'kotlin', 'python', 'go'] as const;
export type Language = (typeof LANGUAGES)[number];

export type Rule = {
  readonly id: string;
  readonly paths: readonly string[];
  readonly tests?: readonly string[];
  readonly suite?: Language;
  readonly workflow?: string;
  readonly none?: true;
  readonly reason: string;
};

export type Areas = {
  readonly runAll: readonly string[];
  readonly runAllRoots: readonly string[];
  /** Files that only some suites load, with those suites. */
  readonly setupFiles: Readonly<Record<string, readonly Language[]>>;
  readonly rules: readonly Rule[];
  /** The reviewed import() and require() calls whose specifier is computed. */
  readonly computedImports?: readonly ComputedImportReview[];
};

export type Selection = {
  readonly mode: 'all' | 'selected';
  readonly reason: string;
  readonly unit: readonly string[];
  readonly e2e: Readonly<Record<Language, readonly string[]>>;
  /** For each selected test: the chain `changed <- importer <- test`, or `rule <id>`. */
  readonly why: Readonly<Record<string, string>>;
};

export type Options = {
  readonly read?: Reader;
  readonly areas?: Areas;
  /** False when the list of changed paths may be missing entries. */
  readonly complete?: boolean;
};

type Model = {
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

const REPOSITORY = path.resolve(import.meta.dirname, '../..');
const SCANNED_DIRECTORY = /^(?:core|shared|languages|scripts|evals)\//u;

function readFromDisk(file: string): string {
  return readFileSync(path.join(REPOSITORY, file), 'utf8');
}

let defaultAreas: Areas | undefined;

/** The rules of test-areas.json, read once so that the model built for them stays cached. */
export function loadAreas(): Areas {
  defaultAreas ??= JSON.parse(readFromDisk('scripts/ci/test-areas.json')) as Areas;
  return defaultAreas;
}

function isScanned(file: string): boolean {
  return (
    file === 'vitest.config.mts' ||
    (CODE_FILE.test(file) && SCANNED_DIRECTORY.test(file) && !/(?:^|\/)fixtures\//u.test(file))
  );
}

function reachable(graph: Graph, start: string): Map<string, string> {
  const parents = new Map<string, string>([[start, start]]);
  const pending = [start];
  for (let node = pending.pop(); node !== undefined; node = pending.pop()) {
    for (const target of graph.get(node) ?? []) {
      if (!parents.has(target)) {
        parents.set(target, node);
        pending.push(target);
      }
    }
  }
  return parents;
}

function validateRules(rules: readonly Rule[]): void {
  for (const rule of rules) {
    const kinds = [rule.tests, rule.suite, rule.workflow, rule.none].filter(
      (kind) => kind !== undefined,
    );
    if (kinds.length !== 1 || rule.paths.length === 0 || rule.reason === '') {
      throw new Error(
        `rule ${rule.id} needs paths, a reason and exactly one of tests, suite, workflow, none`,
      );
    }
  }
}

/** Setup files load only into the suites that enable them, so they are edges of those tests. */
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

/** What every test depends on: the config and its imports, except the suite-only setup files. */
function runAllClosure(graph: Graph, areas: Areas): Set<string> {
  const skipped = new Set(Object.keys(areas.setupFiles));
  const found = new Set<string>();
  const pending = areas.runAllRoots.filter((root) => graph.has(root));
  for (let file = pending.pop(); file !== undefined; file = pending.pop()) {
    if (!found.has(file) && !skipped.has(file)) {
      found.add(file);
      pending.push(...(graph.get(file) ?? []));
    }
  }
  return found;
}

const REVIEW_KINDS = new Set(['project-files', 'package', 'not-a-call', 'repo-files', 'unclear']);

function validateReviews(reviews: readonly ComputedImportReview[]): void {
  for (const review of reviews) {
    const loads = review.loads ?? [];
    if (
      !REVIEW_KINDS.has(review.kind) ||
      review.calls.length === 0 ||
      review.reason === '' ||
      (review.kind === 'repo-files') !== loads.length > 0
    ) {
      throw new Error(
        `the computed import review of ${review.file} needs a known kind, calls, a reason, and loads exactly when it is repo-files`,
      );
    }
  }
}

function buildModel(repoFiles: readonly string[], read: Reader, areas: Areas): Model {
  validateRules(areas.rules);
  const reviews = areas.computedImports ?? [];
  validateReviews(reviews);
  const files = new Set(repoFiles);
  const imports = buildGraph(repoFiles, repoFiles.filter(isScanned), read, reviews);
  const tests = repoFiles.filter((file) => TEST_FILE.test(file)).toSorted();
  const candidates = gateCandidatesOf(tests, { read, exists: (file) => files.has(file) });
  const suites = Object.fromEntries(
    LANGUAGES.map((language) => [
      language,
      new Set(
        candidates
          .filter(({ flags }) => flags.includes(suiteFlag(language)))
          .map(({ file }) => file),
      ),
    ]),
  ) as Record<Language, Set<string>>;
  const graph = withSetupFiles(imports, areas.setupFiles, suites);
  const closures = new Map(tests.map((test) => [test, reachable(graph, test)]));
  const index = new Map<string, string[]>();
  for (const [test, closure] of closures) {
    for (const node of closure.keys()) {
      const testsOfNode = index.get(node);
      if (testsOfNode === undefined) {
        index.set(node, [test]);
      } else {
        testsOfNode.push(test);
      }
    }
  }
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

const models = new WeakMap<readonly string[], Model>();

function modelFor(repoFiles: readonly string[], options: Options): Model {
  const read = options.read ?? readFromDisk;
  const areas = options.areas ?? loadAreas();
  const known = models.get(repoFiles);
  if (known?.read === read && known.areas === areas) {
    return known;
  }
  const built = buildModel(repoFiles, read, areas);
  models.set(repoFiles, built);
  return built;
}

function everything(model: Model | undefined, reason: string): Selection {
  return {
    mode: 'all',
    reason,
    unit: model?.tests ?? [],
    e2e: Object.fromEntries(
      LANGUAGES.map((language) => [language, [...(model?.suites[language] ?? [])].toSorted()]),
    ) as Record<Language, string[]>,
    why: {},
  };
}

function ancestors(file: string): string[] {
  const found: string[] = [];
  for (let dir = path.posix.dirname(file); dir !== '.'; dir = path.posix.dirname(dir)) {
    found.push(dir);
  }
  return found;
}

function chain(model: Model, test: string, node: string, changed: string): string {
  const closure = model.closures.get(test);
  const steps = [changed];
  for (let step = node; step !== test;) {
    if (step !== changed) {
      steps.push(step);
    }
    const parent = closure?.get(step);
    if (parent === undefined) {
      break;
    }
    step = parent;
  }
  return [...steps, test].join(' <- ');
}

/** The scanned files that name a path in a literal, found on demand: only deletions need it. */
function literalReaders(model: Model, deleted: string): string[] {
  return model.repoFiles
    .filter(isScanned)
    .filter((file) =>
      pathLiterals(model.read(file)).some((literal) =>
        literalCandidates(file, literal).includes(deleted),
      ),
    );
}

// Conservative choices, each of which can only select more tests: a rule and the graph both add
// their tests (a path matched by a `none` rule still selects the tests that name it in a
// literal); several matching rules all apply; and a test chain already explained by a rule is
// replaced by the graph chain without dropping the test.
function selectedBy(model: Model, changed: string, selected: Map<string, string>): boolean {
  let covered = false;
  const named = model.files.has(changed) ? [changed] : [changed, ...literalReaders(model, changed)];
  named.push(
    ...model.loadedGlobs.filter((node) =>
      matchesPaths(changed, node.slice(LOADED_GLOB.length).split(' ')),
    ),
  );
  for (const rule of model.areas.rules.filter((entry) => matchesPaths(changed, entry.paths))) {
    covered = true;
    const names =
      rule.suite === undefined
        ? model.tests.filter((test) => matchesPaths(test, rule.tests ?? []))
        : [...model.suites[rule.suite]];
    for (const test of names) {
      if (!selected.has(test)) {
        selected.set(test, `rule ${rule.id}`);
      }
    }
  }
  for (const node of [...named, ...ancestors(changed)]) {
    for (const test of model.index.get(node) ?? []) {
      covered = true;
      if (!selected.has(test) || selected.get(test)?.startsWith('rule ') === true) {
        selected.set(test, chain(model, test, node, changed));
      }
    }
  }
  return covered;
}

function sortedWhy(selected: ReadonlyMap<string, string>): Record<string, string> {
  return Object.fromEntries([...selected].toSorted(([left], [right]) => left.localeCompare(right)));
}

/**
 * The tests that the change can affect. `repoFiles` is every file of the checkout after the change,
 * so a changed path that is not in it was deleted.
 */
export function select(
  changedPaths: readonly string[],
  repoFiles: readonly string[],
  options: Options = {},
): Selection {
  let model: Model;
  try {
    model = modelFor(repoFiles, options);
  } catch (error) {
    return everything(
      undefined,
      `the dependency graph could not be built (${error instanceof Error ? error.message : String(error)})`,
    );
  }
  const changed = [...new Set(changedPaths)].toSorted();
  if (options.complete === false) {
    return everything(model, 'the list of changed files is incomplete');
  }
  if (changed.length === 0) {
    return everything(model, 'no changed file was listed');
  }
  const forced = changed.find(
    (file) => matchesPaths(file, model.areas.runAll) || model.runAllFiles.has(file),
  );
  if (forced !== undefined) {
    return everything(model, `${forced} configures how every test runs`);
  }
  // Conservative: a changed file that imports a module by an expression with no literal prefix,
  // unreviewed or reviewed as unclear in test-areas.json, can reach any file, so every test runs.
  const opaqueFile = changed.find((file) => model.graph.get(file)?.has(OPAQUE_IMPORT) === true);
  if (opaqueFile !== undefined) {
    return everything(model, `${opaqueFile} imports a module by a computed specifier`);
  }
  const selected = new Map<string, string>();
  // Conservative: a test whose closure holds such a file can load any file, so it always runs.
  for (const test of model.index.get(OPAQUE_IMPORT) ?? []) {
    selected.set(test, chain(model, test, OPAQUE_IMPORT, 'any change'));
  }
  for (const file of changed) {
    if (!selectedBy(model, file, selected)) {
      return everything(
        model,
        model.files.has(file)
          ? `${file} is read by no test and matches no rule`
          : `${file} was deleted and no import or path literal names it`,
      );
    }
  }
  const why = sortedWhy(selected);
  const unit = Object.keys(why);
  const e2e = Object.fromEntries(
    LANGUAGES.map((language) => [
      language,
      unit.filter((test) => model.suites[language].has(test)),
    ]),
  ) as Record<Language, string[]>;
  return {
    mode: 'selected',
    reason: `${String(unit.length)} of ${String(model.tests.length)} test files can be affected by ${String(changed.length)} changed files`,
    unit,
    e2e,
    why,
  };
}

/** For the graph invariants in tests: the dependency set of a test, with deleted-path nodes. */
export function dependenciesOf(
  test: string,
  repoFiles: readonly string[],
  options: Options = {},
): ReadonlySet<string> {
  return new Set(modelFor(repoFiles, options).closures.get(test)?.keys());
}

export function testFilesOf(
  repoFiles: readonly string[],
  options: Options = {},
): readonly string[] {
  return modelFor(repoFiles, options).tests;
}

/**
 * The computed imports of the scanned files that the review does not list, as `file:line call`,
 * and the listed calls that no longer occur, as `file call`.
 */
export function unreviewedComputedImports(
  repoFiles: readonly string[],
  options: Options = {},
): { readonly unlisted: readonly string[]; readonly stale: readonly string[] } {
  const model = modelFor(repoFiles, options);
  const reviews = model.areas.computedImports ?? [];
  const found = new Map<string, Set<string>>();
  const unlisted: string[] = [];
  for (const file of model.graph.keys()) {
    if (!model.files.has(file)) {
      continue;
    }
    for (const { line, call } of dynamicImports(model.read(file), file).computed) {
      found.set(file, (found.get(file) ?? new Set()).add(call));
      if (!reviews.some((review) => review.file === file && review.calls.includes(call))) {
        unlisted.push(`${file}:${String(line)} ${call}`);
      }
    }
  }
  const stale = reviews.flatMap((review) =>
    review.calls
      .filter((call) => found.get(review.file)?.has(call) !== true)
      .map((call) => `${review.file} ${call}`),
  );
  return { unlisted, stale };
}

/** The files that no test, rule or run-everything entry accounts for. */
export function unaccountedFiles(repoFiles: readonly string[], options: Options = {}): string[] {
  const model = modelFor(repoFiles, options);
  return repoFiles.filter(
    (file) =>
      !(
        model.index.has(file) ||
        ancestors(file).some((dir) => model.index.has(dir)) ||
        model.runAllFiles.has(file) ||
        matchesPaths(file, model.areas.runAll) ||
        model.areas.rules.some((rule) => matchesPaths(file, rule.paths))
      ),
  );
}

type Cli = {
  readonly base: string | undefined;
  readonly suite: 'unit' | Language | undefined;
  readonly changed: readonly string[] | undefined;
  readonly json: boolean;
  readonly run: boolean;
  readonly extra: readonly string[];
};

function parseArguments(args: readonly string[]): Cli {
  const split = args.indexOf('--');
  const own = split === -1 ? args : args.slice(0, split);
  const value = (name: string): string | undefined =>
    own.includes(name) ? own[own.indexOf(name) + 1] : undefined;
  const suite = value('--suite');
  if (
    suite !== undefined &&
    suite !== 'unit' &&
    !LANGUAGES.some((language) => language === suite)
  ) {
    throw new Error(`--suite is unit, ${LANGUAGES.join(', ')}`);
  }
  return {
    base: own.includes('--base') ? value('--base') : undefined,
    suite: suite as Cli['suite'],
    changed: own.includes('--changed')
      ? (value('--changed') ?? '').split(',').filter(Boolean)
      : undefined,
    json: own.includes('--json'),
    run: own.includes('--run'),
    extra: split === -1 ? [] : args.slice(split + 1),
  };
}

function git(...args: string[]): string[] {
  return execFileSync('git', args, { cwd: REPOSITORY, encoding: 'utf8', maxBuffer: 1 << 28 })
    .split('\n')
    .filter(Boolean);
}

function checkout(): string[] {
  return git('ls-files', '--cached', '--others', '--exclude-standard').filter((file) =>
    existsSync(path.join(REPOSITORY, file)),
  );
}

function changedSince(base: string): string[] {
  const [mergeBase] = git('merge-base', base, 'HEAD');
  if (mergeBase === undefined) {
    throw new Error(`no merge base of ${base} and HEAD`);
  }
  return [
    ...git('diff', '--name-only', '--no-renames', mergeBase),
    ...git('ls-files', '--others', '--exclude-standard'),
  ];
}

function listed(selection: Selection, suite: Cli['suite']): readonly string[] {
  if (suite === undefined || suite === 'unit') {
    return selection.unit;
  }
  return selection.e2e[suite];
}

function describeSelection(selection: Selection, suite: Cli['suite']): string {
  const counts = [
    `unit ${String(selection.unit.length)}`,
    ...LANGUAGES.map((language) => `${language} ${String(selection.e2e[language].length)}`),
  ].join(', ');
  const files = listed(selection, suite).map((file) => `  ${selection.why[file] ?? file}`);
  return [
    `mode: ${selection.mode}`,
    `reason: ${selection.reason}`,
    `files: ${counts}`,
    ...files,
  ].join('\n');
}

function runSelection(
  selection: Selection,
  suite: NonNullable<Cli['suite']>,
  extra: readonly string[],
): number {
  const files = listed(selection, suite);
  if (selection.mode === 'selected' && files.length === 0) {
    console.log(`No ${suite} test is affected.`);
    return 0;
  }
  const directory = mkdtempSync(path.join(tmpdir(), 'nitpicker-selection-'));
  try {
    const file = path.join(directory, 'selection.json');
    writeFileSync(file, JSON.stringify(files));
    const script = suite === 'unit' ? 'test' : `test:${suite}`;
    const { status } = spawnSync(
      'npm',
      ['run', script, ...(extra.length > 0 ? ['--', ...extra] : [])],
      {
        cwd: REPOSITORY,
        stdio: 'inherit',
        env: {
          ...process.env,
          ...(selection.mode === 'selected' ? { NITPICKER_TEST_SELECTION: file } : {}),
        },
      },
    );
    return status ?? 1;
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
}

if (
  process.argv[1] !== undefined &&
  import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href
) {
  const cli = parseArguments(process.argv.slice(2));
  if (cli.base === undefined && cli.changed === undefined) {
    throw new Error('pass --base <ref> or --changed <file,...>');
  }
  const selection = select(cli.changed ?? changedSince(cli.base ?? ''), checkout());
  if (cli.run) {
    process.exitCode = runSelection(selection, cli.suite ?? 'unit', cli.extra);
  } else {
    console.log(
      cli.json ? JSON.stringify(selection, null, 2) : describeSelection(selection, cli.suite),
    );
  }
}
