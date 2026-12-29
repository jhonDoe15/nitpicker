import { existsSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { availableParallelism } from 'node:os';
import path from 'node:path';
import { runGit } from '../../../../core/diff/git/repository/command.mts';
import { diffFromBase } from '../../../../core/tooling/git/base-diff.mts';
import { execute, failure } from '../execution/cargo-process.mts';
import { forgetLastBuild } from '../execution/build-folders/last-build.mts';
import { packageArguments } from '../execution/cargo-scope.mts';
import {
  fieldOf,
  listOf,
  numberOr,
  parseJson,
  textOf,
} from '../../../../shared/values/readers.mts';
import type { CargoWorkspace, ProcessResult, RustContext } from '../rust-types.mts';

export type MutantOutcome = {
  readonly file: string;
  readonly line: number;
  readonly column: number;
  readonly endLine: number;
  readonly endColumn: number;
  readonly function?: string | undefined;
  readonly genre: string;
  readonly replacement: string;
  readonly summary: string;
};

export type MutationRun = {
  readonly baseline: 'passed' | 'failed' | 'skipped';
  readonly mutants: readonly MutantOutcome[];
};

const SKIPPED = 'skipped';
const MUTANTS_RULE = 'cargo-mutants-failed';
const OUTPUT_FOLDER = 'mutants.out';
const BUILD_FOLDER = 'mutants-target';
const CLEAN_COMMAND = ['cargo', 'clean', '--workspace'];
const PARALLEL_COPIES = 'CARGO_MUTANTS_JOBS';
const OWN_BUILD_OF_EACH_COPY = 'target';
const CORES_WITH_DEPENDENCIES = 4;
const MIN_PARALLEL_MUTANTS = 100;
const DIFF_FILE = 'mutants.diff';
const RUST_FILE_HEADER = /^\+\+\+ b\/.+\.rs$/mu;
const FINISHED_STATUSES = new Set([0, 2, 3, 4]);

function changeDiff(context: RustContext, workspace: CargoWorkspace): string | undefined {
  if (context.baselineRoot === undefined) {
    return undefined;
  }
  const offset = path.relative(context.projectRoot, workspace.workspaceRoot);
  return diffFromBase({
    runGit,
    baselineRoot: path.resolve(context.baselineRoot, offset),
    projectRoot: workspace.workspaceRoot,
    args: ['--relative', '--no-color', '--no-ext-diff', '--find-renames'],
  });
}

function positionOf(span: unknown, edge: string): { line: number; column: number } {
  const at = fieldOf(span, edge);
  return { line: numberOr(fieldOf(at, 'line'), 0), column: numberOr(fieldOf(at, 'column'), 0) };
}

function outcomeOf(entry: unknown): MutantOutcome | undefined {
  const mutant = fieldOf(fieldOf(entry, 'scenario'), 'Mutant');
  if (mutant === undefined) {
    return undefined;
  }
  const span = fieldOf(mutant, 'span');
  const start = positionOf(span, 'start');
  const end = positionOf(span, 'end');
  const name = fieldOf(fieldOf(mutant, 'function'), 'function_name');
  return {
    file: textOf(fieldOf(mutant, 'file')),
    line: start.line,
    column: start.column,
    endLine: end.line,
    endColumn: end.column,
    ...(typeof name === 'string' ? { function: name } : {}),
    genre: textOf(fieldOf(mutant, 'genre')),
    replacement: textOf(fieldOf(mutant, 'replacement')),
    summary: textOf(fieldOf(entry, 'summary')),
  };
}

function baselineOf(baseline: unknown): MutationRun['baseline'] {
  if (baseline === undefined) {
    return SKIPPED;
  }
  return fieldOf(baseline, 'summary') === 'Success' ? 'passed' : 'failed';
}

/** The baseline and the mutants of a cargo-mutants `outcomes.json`. */
export function parseOutcomes(text: string): MutationRun {
  const outcomes = listOf(fieldOf(parseJson(text), 'outcomes'));
  const baseline = outcomes.find((entry) => fieldOf(entry, 'scenario') === 'Baseline');
  return {
    baseline: baselineOf(baseline),
    mutants: outcomes.map(outcomeOf).filter((outcome) => outcome !== undefined),
  };
}

function mutantsCommand(context: RustContext, workspace: CargoWorkspace, diff: string | undefined) {
  const diffFile = path.join(context.targetDirectory, DIFF_FILE);
  if (diff !== undefined) {
    writeFileSync(diffFile, diff);
  }
  return [
    'cargo',
    'mutants',
    '--output',
    context.targetDirectory,
    '--no-shuffle',
    '--cap-lints=true',
    ...packageArguments(context, workspace, { option: '--package', all: '--workspace' }),
    ...(diff === undefined ? [] : ['--in-diff', diffFile]),
  ];
}

function cappedMutantCount(context: RustContext, command: readonly string[]): number | undefined {
  const listing = execute(context, [...command, '--list'], { targetDirectory: 'own' });
  if (listing.status !== 0 || listing.error !== undefined) {
    return undefined;
  }
  const lines = listing.stdout.trim();
  return lines === '' ? 0 : lines.split('\n', MIN_PARALLEL_MUTANTS).length;
}

function minimumCores({ packages }: CargoWorkspace): number {
  return packages.length === 1 && packages[0]?.dependencyFree === true
    ? 2
    : CORES_WITH_DEPENDENCIES;
}

function executeMutants(
  context: RustContext,
  workspace: CargoWorkspace,
  command: readonly string[],
): ProcessResult | undefined {
  const { environment } = context;
  if (environment[PARALLEL_COPIES] !== undefined) {
    return execute(context, command, { targetDirectory: 'own' });
  }
  if (
    availableParallelism() < minimumCores(workspace) ||
    environment['CARGO_BUILD_BUILD_DIR'] !== undefined ||
    environment['CARGO_BUILD_TARGET_DIR'] !== undefined
  ) {
    return executeKeepingBuild(context, workspace, command);
  }
  const count = cappedMutantCount(context, command);
  if (count === 0) {
    return undefined;
  }
  if (count === undefined || count < MIN_PARALLEL_MUTANTS) {
    return executeKeepingBuild(context, workspace, command);
  }
  const parallel = {
    ...context,
    targetDirectory: OWN_BUILD_OF_EACH_COPY,
    environment: {
      ...environment,
      [PARALLEL_COPIES]: '2',
      CARGO_BUILD_BUILD_DIR: OWN_BUILD_OF_EACH_COPY,
    },
  };
  return execute(parallel, command);
}

function executeKeepingBuild(
  context: RustContext,
  workspace: CargoWorkspace,
  command: readonly string[],
): ProcessResult {
  const targetDirectory = path.join(context.targetDirectory, BUILD_FOLDER);
  forgetLastBuild(targetDirectory, workspace);
  const environment = { ...context.environment, CARGO_BUILD_BUILD_DIR: targetDirectory };
  const build = { ...context, targetDirectory, environment };
  if (existsSync(targetDirectory) && execute(build, CLEAN_COMMAND).status !== 0) {
    rmSync(targetDirectory, { recursive: true, force: true });
  }
  return execute(build, command);
}

function finishedRun(result: ProcessResult, outcomes: string): MutationRun | undefined {
  if (result.error !== undefined || !FINISHED_STATUSES.has(result.status ?? -1)) {
    return undefined;
  }
  if (existsSync(outcomes)) {
    return parseOutcomes(readFileSync(outcomes, 'utf8'));
  }
  return result.status === 0 ? { baseline: SKIPPED, mutants: [] } : undefined;
}

/**
 * Mutates the Rust lines the change added or edited (every line when there is no base to compare
 * with) and runs the tests against each mutant, in a copy of the project that cargo-mutants makes.
 */
export function runMutants(context: RustContext, workspace: CargoWorkspace): MutationRun {
  const diff = changeDiff(context, workspace);
  if (diff !== undefined && !RUST_FILE_HEADER.test(diff)) {
    return { baseline: SKIPPED, mutants: [] };
  }
  const outcomes = path.join(context.targetDirectory, OUTPUT_FOLDER, 'outcomes.json');
  rmSync(path.dirname(outcomes), { recursive: true, force: true });
  const command = mutantsCommand(context, workspace, diff);
  const result = executeMutants(context, workspace, command);
  if (result === undefined) {
    return { baseline: SKIPPED, mutants: [] };
  }
  const run = finishedRun(result, outcomes);
  if (run === undefined) {
    throw failure(context, { command, result, rule: MUTANTS_RULE });
  }
  return run;
}
