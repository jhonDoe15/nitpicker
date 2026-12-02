import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { TEST_FILE, TEST_FILES, suiteFiles } from '../e2e-gates.mts';
import { type Durations, assignShards } from '../sequencer.mts';
import { fieldsOf, listOf } from '../../json/fields.mts';
import type { Environment } from '../../../shared/processes/environment.mts';

/**
 * A selection of test files written by scripts/ci/affected-tests.mts, as a JSON file: a list of
 * repository-relative paths, or `{ "files": [...], "shards": [1, 3] }` where `shards` names the
 * shards the selecting job expects to hold at least one file.
 */
export type Selection = {
  readonly files: readonly string[];
  readonly shards: readonly number[] | undefined;
};

function names(value: unknown, what: string): string[] {
  const entries = listOf(value);
  if (!entries.every((entry) => typeof entry === 'string')) {
    throw new TypeError(`${what} must list file paths`);
  }
  return entries.filter((entry) => typeof entry === 'string');
}

export function readSelection(file: string): Selection {
  const parsed: unknown = JSON.parse(readFileSync(file, 'utf8'));
  const fields = fieldsOf(parsed);
  if (fields === undefined) {
    return { files: names(parsed, `the selection ${file}`), shards: undefined };
  }
  const shards = fields['shards'];
  return {
    files: names(fields['files'], `the files of the selection ${file}`),
    shards: shards === undefined ? undefined : listOf(shards).filter((s) => typeof s === 'number'),
  };
}

/**
 * The files vitest runs under a selection: the suite's files that the selection names, or, with no
 * suite flag, the selected test files.
 */
export function includeUnder(
  suite: readonly string[],
  selection: Selection | undefined,
  everything: readonly string[],
): readonly string[] {
  if (selection === undefined) {
    return suite.length === 0 ? everything : suite;
  }
  const selected = new Set(selection.files);
  return suite.length === 0
    ? selection.files.filter((file) => TEST_FILE.test(file))
    : suite.filter((file) => selected.has(file));
}

/** The `include` and `passWithNoTests` settings of vitest.config.mts. */
export type TestInclude = {
  readonly include: readonly string[];
  readonly passWithNoTests: boolean;
};

/**
 * What Vitest runs under `environment`: the files of the enabled suite, or every test file, narrowed
 * to the selection that NITPICKER_TEST_SELECTION names (scripts/ci/affected-tests.mts writes it).
 * An empty selection passes.
 */
export function testInclude(root: string, environment: Environment): TestInclude {
  const selectionFile = environment['NITPICKER_TEST_SELECTION'];
  const selection =
    selectionFile === undefined || selectionFile === '' ? undefined : readSelection(selectionFile);
  return {
    include: includeUnder(suiteFiles(root, environment), selection, TEST_FILES),
    passWithNoTests: selection !== undefined,
  };
}

export type SelectedPlan = {
  readonly files: readonly string[];
  readonly shards: readonly (readonly string[])[];
  /** The 1-based indices of the shards that hold a file. */
  readonly indices: readonly number[];
};

/**
 * The shard plan of the suite's files that a selection names; empty shards stay empty, because a
 * selection runs only the suite's files that it names, so a shard may hold none.
 */
export function selectedPlan({
  suiteFiles,
  durations,
  count,
  selection,
}: {
  readonly suiteFiles: readonly string[];
  readonly durations: Durations;
  readonly count: number;
  readonly selection: Selection;
}): SelectedPlan {
  const selected = new Set(selection.files);
  const files = suiteFiles.filter((file) => selected.has(file)).toSorted();
  const shards = assignShards(files, durations, count);
  const indices = shards.flatMap((shard, position) => (shard.length > 0 ? [position + 1] : []));
  if (selection.shards !== undefined && selection.shards.join() !== indices.join()) {
    throw new Error(
      `the selection expects shards [${selection.shards.join(', ')}] but its files fill [${indices.join(', ')}]`,
    );
  }
  return { files, shards, indices };
}

type SuitePlan = Pick<SelectedPlan, 'files' | 'shards'>;

/**
 * The shard plan verify-e2e-shards.mts checks: every file of the suite, where no shard may be
 * empty, or under a selection the plan of selectedPlan.
 */
export function suitePlan({
  suiteFiles,
  durations,
  count,
  selection,
}: {
  readonly suiteFiles: readonly string[];
  readonly durations: Durations;
  readonly count: number;
  readonly selection: Selection | undefined;
}): SuitePlan {
  if (selection !== undefined) {
    return selectedPlan({ suiteFiles, durations, count, selection });
  }
  const shards = assignShards(suiteFiles, durations, count);
  assert.ok(
    shards.every((shard) => shard.length > 0),
    'a shard of the suite is empty',
  );
  return { files: suiteFiles, shards };
}

/**
 * The arguments of verify-e2e-shards.mts: the suites to check, then optionally `--selection <file>`
 * with the selection those suites run under.
 */
export function verifyArguments(args: readonly string[]): {
  readonly languages: readonly string[];
  readonly selection: Selection | undefined;
} {
  const at = args.indexOf('--selection');
  if (at === -1) {
    return { languages: args, selection: undefined };
  }
  const file = args[at + 1];
  assert.ok(file !== undefined, '--selection needs a file');
  return { languages: args.slice(0, at), selection: readSelection(file) };
}
