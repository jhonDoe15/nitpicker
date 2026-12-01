// Checks the selector against a tool we did not write. Vitest derives the tests a change affects
// from its own module graph (`vitest related`); for a seeded sample of change sets, every test that
// Vitest lists must be in our selection, or our selection must be "all". A test Vitest lists and we
// do not is a missed edge in graph/import-graph.mts, so the fix belongs in the scanner, not the check.
//
//   node scripts/ci/verify-affected-tests.mts
//   NITPICKER_VERIFY_SAMPLE=200 NITPICKER_VERIFY_SEED=7 node scripts/ci/verify-affected-tests.mts
//
// It needs `npm ci` and takes minutes (Vitest transforms every test file), so it runs in its own
// workflow, not in the unit shards.
import { execFileSync } from 'node:child_process';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { createVitest } from 'vitest/node';
import { dependenciesOf, select, testFilesOf } from './affected-tests.mts';

const root = path.resolve(import.meta.dirname, '../..');
const DEFAULT_SAMPLE = 25;
const CODE = /\.(?:mts|mjs|cts|cjs|ts|js)$/u;
const SAMPLED_DIRECTORY = /^(?:core|shared|languages|scripts)\//u;

function random(seed: number): () => number {
  let state = seed;
  return () => {
    state = (state + 0x6d2b79f5) | 0;
    let value = Math.imul(state ^ (state >>> 15), 1 | state);
    value = (value + Math.imul(value ^ (value >>> 7), 61 | value)) ^ value;
    return ((value ^ (value >>> 14)) >>> 0) / 2 ** 32;
  };
}

function tracked(): string[] {
  return execFileSync('git', ['ls-files', '--cached', '--others', '--exclude-standard'], {
    cwd: root,
    encoding: 'utf8',
    maxBuffer: 1 << 28,
  })
    .split('\n')
    .filter(Boolean);
}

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

// Half of the sampled files come from the dependency sets of our own graph, so that the sample
// holds files tests really depend on; the rest come from anywhere in the code, which finds edges
// that only Vitest sees.
function changeSets(files: readonly string[], count: number, seed: number): string[][] {
  const next = random(seed);
  const code = files.filter((file) => CODE.test(file) && SAMPLED_DIRECTORY.test(file));
  const tests = testFilesOf(files);
  const reached = [
    ...new Set(
      tests
        .filter((_, position) => position % 7 === 0)
        .flatMap((test) => [...dependenciesOf(test, files)]),
    ),
  ]
    .filter((file) => code.includes(file))
    .toSorted();
  const pick = (from: readonly string[]): string => from[Math.floor(next() * from.length)] ?? '';
  return Array.from({ length: count }, () => {
    const size = 1 + Math.floor(next() * 3);
    return Array.from({ length: size }, () => pick(next() < 0.5 ? reached : code));
  });
}

export type Miss = {
  readonly test: string;
  readonly changeSet: readonly string[];
  /** How many files our closure of the test holds, to tell a missing edge from a missing test. */
  readonly ourDependencies: number;
};

/** The tests Vitest relates to a change set that our selection leaves out. */
export function missesFor(
  changeSet: readonly string[],
  vitestTests: readonly string[],
  files: readonly string[],
): Miss[] {
  const ours = select(changeSet, files);
  if (ours.mode === 'all') {
    return [];
  }
  const selected = new Set(ours.unit);
  return vitestTests
    .filter((test) => !selected.has(test))
    .map((test) => ({ test, changeSet, ourDependencies: dependenciesOf(test, files).size }));
}

async function main(): Promise<number> {
  const count = Number(process.env['NITPICKER_VERIFY_SAMPLE'] ?? DEFAULT_SAMPLE);
  const seed = Number(process.env['NITPICKER_VERIFY_SEED'] ?? 20_260_201);
  const files = tracked();
  const started = performance.now();
  const oracle = await openOracle();
  const misses: Miss[] = [];
  let everything = 0;
  try {
    for (const changeSet of changeSets(files, count, seed)) {
      const vitestTests = await oracle.related(changeSet);
      everything += select(changeSet, files).mode === 'all' ? 1 : 0;
      misses.push(...missesFor(changeSet, vitestTests, files));
    }
  } finally {
    await oracle.close();
  }
  const seconds = Math.round((performance.now() - started) / 1000);
  console.log(
    `${String(count)} change sets (${String(everything)} select everything) checked against Vitest in ${String(seconds)}s`,
  );
  for (const { test, changeSet, ourDependencies } of misses) {
    console.error(
      `MISSED ${test}: Vitest relates it to [${changeSet.join(', ')}]; our selection leaves it out (our closure of it holds ${String(ourDependencies)} files)`,
    );
  }
  return misses.length === 0 ? 0 : 1;
}

if (
  process.argv[1] !== undefined &&
  import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href
) {
  process.exitCode = await main();
}
