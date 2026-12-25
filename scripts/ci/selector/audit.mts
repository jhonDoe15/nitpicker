import { dynamicImports } from '../graph/import-graph.mts';
import { matchesPaths } from '../graph/paths.mts';
import type { Output } from './cli.mts';
import { type Model, ancestors, dependenciesIn } from './model.mts';
import { random } from './sampling.mts';
import { type Selection, selectIn } from './select.mts';

export type ComputedImportAudit = {
  readonly unlisted: readonly string[];
  readonly stale: readonly string[];
};

const DEFAULT_SAMPLE = 25;
const DEFAULT_SEED = 20_260_201;
const TEST_STRIDE = 7;
const MAX_FILES_PER_CHANGE = 3;
const REACHED_SHARE = 0.5;
const MILLISECONDS_PER_SECOND = 1000;
const CODE = /\.(?:mts|mjs|cts|cjs|ts|js)$/u;
const SAMPLED_DIRECTORY = /^(?:core|shared|languages|scripts)\//u;

type FoundCall = { readonly file: string; readonly line: number; readonly call: string };

function foundCalls(model: Model): FoundCall[] {
  return [...model.graph.keys()]
    .filter((file) => model.files.has(file))
    .flatMap((file) =>
      dynamicImports(model.read(file), file).computed.map(({ line, call }) => ({
        file,
        line,
        call,
      })),
    );
}

/**
 * The computed imports of the scanned files that the review does not list, as `file:line call`,
 * and the listed calls that no longer occur, as `file call`, in a model of the checkout.
 */
export function unreviewedIn(model: Model): ComputedImportAudit {
  const reviews = model.areas.computedImports ?? [];
  const found = foundCalls(model);
  const foundKeys = new Set(found.map(({ file, call }) => JSON.stringify([file, call])));
  const unlisted = found
    .filter(
      ({ file, call }) =>
        !reviews.some((review) => review.file === file && review.calls.includes(call)),
    )
    .map(({ file, line, call }) => `${file}:${String(line)} ${call}`);
  const stale = reviews.flatMap((review) =>
    review.calls
      .filter((call) => !foundKeys.has(JSON.stringify([review.file, call])))
      .map((call) => `${review.file} ${call}`),
  );
  return { unlisted, stale };
}

/** The gated edges of test-areas.json that are no import of the checkout, as `from -> to`. */
export function staleGatesIn(model: Model): string[] {
  return (model.areas.languageGates ?? [])
    .flatMap((gate) => gate.edges)
    .filter(({ from, to }) => model.graph.get(from)?.has(to) !== true)
    .map(({ from, to }) => `${from} -> ${to}`);
}

/** The files that no test, rule or run-everything entry accounts for, in a model of the checkout. */
export function unaccountedIn(model: Model): string[] {
  return model.repoFiles.filter(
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

/** Vitest's own answer to which tests a change set affects (`vitest related`). */
export type Oracle = {
  readonly related: (changed: readonly string[]) => Promise<string[]>;
  readonly close: () => Promise<void>;
};

/** What checkAgainstVitest reads and writes; verify-affected-tests.mts passes the real ones. */
export type OracleCheck = {
  readonly environment: NodeJS.ProcessEnv;
  readonly loadModel: () => Model;
  readonly openOracle: () => Promise<Oracle>;
  readonly stdout: Output;
  readonly stderr: Output;
};

type Miss = {
  readonly test: string;
  readonly changeSet: readonly string[];
  readonly ourDependencies: number;
};

function reachedCode(model: Model, code: ReadonlySet<string>): string[] {
  const reached = new Set(
    model.tests
      .filter((_, position) => position % TEST_STRIDE === 0)
      .flatMap((test) => [...dependenciesIn(model, test)]),
  );
  return [...reached].filter((file) => code.has(file)).toSorted();
}

function changeSets(model: Model, count: number, seed: number): string[][] {
  const next = random(seed);
  const code = new Set(
    model.repoFiles.filter((file) => CODE.test(file) && SAMPLED_DIRECTORY.test(file)),
  );
  const everywhere = [...code];
  const reached = reachedCode(model, code);
  function pick(from: readonly string[]): string {
    return from[Math.floor(next() * from.length)] ?? '';
  }
  return Array.from({ length: count }, () => {
    const size = 1 + Math.floor(next() * MAX_FILES_PER_CHANGE);
    return Array.from({ length: size }, () => pick(next() < REACHED_SHARE ? reached : everywhere));
  });
}

type Comparison = {
  readonly model: Model;
  readonly changeSet: readonly string[];
  readonly selection: Selection;
  readonly vitestTests: readonly string[];
};

function missesFor({ model, changeSet, selection, vitestTests }: Comparison): Miss[] {
  if (selection.mode === 'all') {
    return [];
  }
  const selected = new Set(selection.unit);
  return vitestTests
    .filter((test) => !selected.has(test))
    .map((test) => ({ test, changeSet, ourDependencies: dependenciesIn(model, test).size }));
}

function describeMiss({ test, changeSet, ourDependencies }: Miss): string {
  return `MISSED ${test}: Vitest relates it to [${changeSet.join(', ')}]; our selection leaves it out (our closure of it holds ${String(ourDependencies)} files)\n`;
}

async function compareAll(
  model: Model,
  changes: readonly (readonly string[])[],
  oracle: Oracle,
): Promise<{ everything: number; misses: Miss[] }> {
  const misses: Miss[] = [];
  let everything = 0;
  try {
    for (const changeSet of changes) {
      const vitestTests = await oracle.related(changeSet);
      const selection = selectIn(model, changeSet);
      everything += selection.mode === 'all' ? 1 : 0;
      for (const miss of missesFor({ model, changeSet, selection, vitestTests })) {
        misses.push(miss);
      }
    }
  } finally {
    await oracle.close();
  }
  return { everything, misses };
}

/**
 * Checks the selector against Vitest's module graph for NITPICKER_VERIFY_SAMPLE change sets seeded
 * by NITPICKER_VERIFY_SEED; exit code 1 when Vitest relates a test that our selection, short of
 * "all", leaves out: a missed edge in graph/import-graph.mts. verify-affected-tests.mts runs it in
 * its own workflow, as it needs `npm ci` and minutes.
 */
export async function checkAgainstVitest(check: OracleCheck): Promise<number> {
  const count = Number(check.environment['NITPICKER_VERIFY_SAMPLE'] || DEFAULT_SAMPLE);
  const seed = Number(check.environment['NITPICKER_VERIFY_SEED'] || DEFAULT_SEED);
  const started = performance.now();
  const model = check.loadModel();
  const changes = changeSets(model, count, seed);
  const oracle = await check.openOracle();
  const { everything, misses } = await compareAll(model, changes, oracle);
  const seconds = Math.round((performance.now() - started) / MILLISECONDS_PER_SECOND);
  check.stdout.write(
    `${String(count)} change sets (${String(everything)} select everything) checked against Vitest in ${String(seconds)}s\n`,
  );
  for (const miss of misses) {
    check.stderr.write(describeMiss(miss));
  }
  return misses.length === 0 ? 0 : 1;
}
