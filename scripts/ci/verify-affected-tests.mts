import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { createVitest } from 'vitest/node';
import {
  type Model,
  type Selection,
  createModel,
  dependenciesIn,
  selectIn,
} from './affected-tests.mts';
import { random, tracked } from './selector/sampling.mts';

const root = path.resolve(import.meta.dirname, '../..');
const DEFAULT_SAMPLE = 25;
const DEFAULT_SEED = 20_260_201;
const TEST_STRIDE = 7;
const MAX_FILES_PER_CHANGE = 3;
const REACHED_SHARE = 0.5;
const CODE = /\.(?:mts|mjs|cts|cjs|ts|js)$/u;
const SAMPLED_DIRECTORY = /^(?:core|shared|languages|scripts)\//u;

type Oracle = {
  /** The tests Vitest's module graph relates to the changed files. */
  readonly related: (changed: readonly string[]) => Promise<string[]>;
  readonly close: () => Promise<void>;
};

async function openOracle(): Promise<Oracle> {
  const context = await createVitest('test', {
    config: path.join(root, 'vitest.config.mts'),
    watch: false,
    root,
  });
  return {
    related: async (changed) => {
      context.config.related = changed.map((file) => path.join(root, file));
      const specifications = await context.getRelevantTestSpecifications();
      return [...new Set(specifications.map(({ moduleId }) => path.relative(root, moduleId)))];
    },
    close: async () => {
      await context.close();
    },
  };
}

function reachedCode(model: Model, code: ReadonlySet<string>): string[] {
  const reached = new Set(
    model.tests
      .filter((_, position) => position % TEST_STRIDE === 0)
      .flatMap((test) => [...dependenciesIn(model, test)]),
  );
  return [...reached].filter((file) => code.has(file)).toSorted();
}

/**
 * A seeded sample of change sets. Half of the sampled files come from the dependency sets of our
 * own graph, so that the sample holds files tests really depend on; the rest come from anywhere in
 * the code, which finds edges that only Vitest sees.
 */
function changeSets(model: Model, count: number, seed: number): string[][] {
  const next = random(seed);
  const code = new Set(
    model.repoFiles.filter((file) => CODE.test(file) && SAMPLED_DIRECTORY.test(file)),
  );
  const everywhere = [...code];
  const reached = reachedCode(model, code);
  const pick = (from: readonly string[]): string => from[Math.floor(next() * from.length)] ?? '';
  return Array.from({ length: count }, () => {
    const size = 1 + Math.floor(next() * MAX_FILES_PER_CHANGE);
    return Array.from({ length: size }, () => pick(next() < REACHED_SHARE ? reached : everywhere));
  });
}

export type Miss = {
  readonly test: string;
  readonly changeSet: readonly string[];
  /** How many files our closure of the test holds, to tell a missing edge from a missing test. */
  readonly ourDependencies: number;
};

export type Comparison = {
  readonly model: Model;
  readonly changeSet: readonly string[];
  readonly selection: Selection;
  readonly vitestTests: readonly string[];
};

/**
 * The tests Vitest relates to a change set that our selection leaves out. Vitest derives the tests
 * a change affects from its own module graph (`vitest related`); every test it lists must be in
 * our selection, or our selection must be "all". A test Vitest lists and we do not is a missed
 * edge in graph/import-graph.mts, so the fix belongs in the scanner, not the check.
 */
export function missesFor({ model, changeSet, selection, vitestTests }: Comparison): Miss[] {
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
  count: number,
  seed: number,
): Promise<{ everything: number; misses: Miss[] }> {
  const oracle = await openOracle();
  const misses: Miss[] = [];
  let everything = 0;
  try {
    for (const changeSet of changeSets(model, count, seed)) {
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
 * Checks the selector against a tool we did not write, for a seeded sample of change sets, and
 * returns the exit code. It needs `npm ci` and takes minutes (Vitest transforms every test file),
 * so it runs in its own workflow, not in the unit shards.
 *
 *   node scripts/ci/verify-affected-tests.mts
 *   NITPICKER_VERIFY_SAMPLE=200 NITPICKER_VERIFY_SEED=7 node scripts/ci/verify-affected-tests.mts
 */
export async function main(): Promise<number> {
  const count = Number(process.env['NITPICKER_VERIFY_SAMPLE'] || DEFAULT_SAMPLE);
  const seed = Number(process.env['NITPICKER_VERIFY_SEED'] || DEFAULT_SEED);
  const started = performance.now();
  const model = createModel(tracked(root), {});
  const { everything, misses } = await compareAll(model, count, seed);
  const seconds = Math.round((performance.now() - started) / 1000);
  process.stdout.write(
    `${String(count)} change sets (${String(everything)} select everything) checked against Vitest in ${String(seconds)}s\n`,
  );
  for (const miss of misses) {
    process.stderr.write(describeMiss(miss));
  }
  return misses.length === 0 ? 0 : 1;
}

if (
  process.argv[1] !== undefined &&
  import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href
) {
  process.exitCode = await main();
}
