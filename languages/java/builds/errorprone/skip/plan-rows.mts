import path from 'node:path';
import { engineFindingOf, HAND_BACK_RULE } from '../../../../../shared/engine/engine-rows.mts';
import { fieldOf, listOf, textsOf } from '../../../../../shared/values/readers.mts';
import { projectArguments, type ArgumentSet } from '../engine-arguments.mts';
import { ruleMessages, type EngineRow } from '../engine-diagnostics.mts';
import { NOT_DISABLEABLE } from '../options/check-levels.mts';
import { lombokUnsuppressed } from './runner-checks.mts';
import type { SourceSetPlan } from './source-set-plan.mts';

const MAY_REPORT = '_MayReport';
const LOMBOK_REWRITE = '_LombokRewrite';
const CRASH = '_Crash';
const FINDINGS = 'findings';
const CHECKS_SUGGESTING_ONLY_IF_FIX_RECOMPILES = new Set([
  'MutableGuiceModule',
  'StaticMockMember',
  'TruthAssertExpected',
]);
const SUGGESTION = '\n  Did you mean ';

function checksByFile(report: unknown, kind: string): ReadonlyMap<string, readonly string[]> {
  const rows = listOf(fieldOf(report, FINDINGS)).map(engineFindingOf);
  return new Map(
    rows
      .filter(({ rule }) => rule === kind)
      .map(({ file, message }) => [file, message.split(',').filter(Boolean)] as const),
  );
}

/** For each file, the checks the engine was asked about that may report there. */
export function mayReportOf(report: unknown): ReadonlyMap<string, readonly string[]> {
  return checksByFile(report, MAY_REPORT);
}

/** For each file, the engine's checks that it cannot answer there and leaves to Error Prone. */
export function handBackOf(report: unknown): ReadonlyMap<string, readonly string[]> {
  return checksByFile(report, HAND_BACK_RULE);
}

/**
 * The files compiled in a pass of their own under `lombok.addSuppressWarnings = false`, the checks off there, and the
 * files Error Prone skips by the project's excluded paths.
 */
export type LombokPasses = {
  readonly unsuppressed: ReadonlySet<string>;
  readonly lombokOff: readonly string[];
  readonly excluded: (file: string) => boolean;
};

/**
 * For each file, the checks among `run` that Error Prone crashes on there, leaving out files it skips and checks
 * their compile pass turns off. A run turns a crashed check off for the whole pass, so the file goes to Error Prone
 * with the check, which crashes the same way, and the engine's findings of the check are dropped in every file of the
 * pass (`withoutCrashed`).
 */
export function crashesOf(
  report: unknown,
  run: readonly string[],
  { unsuppressed, lombokOff, excluded }: LombokPasses,
): ReadonlyMap<string, readonly string[]> {
  const wanted = new Set(run);
  const crashes = [...checksByFile(report, CRASH)]
    .filter(([file]) => !excluded(file))
    .map(
      ([file, checks]) =>
        [
          file,
          checks.filter(
            (check) => wanted.has(check) && !(unsuppressed.has(file) && lombokOff.includes(check)),
          ),
        ] as const,
    );
  return new Map(crashes.filter(([, checks]) => checks.length > 0));
}

function crashedIn(
  crashes: ReadonlyMap<string, readonly string[]>,
  unsuppressed: ReadonlySet<string>,
  quiet: boolean,
): Set<string> {
  return new Set(
    [...crashes]
      .filter(([file]) => unsuppressed.has(file) === quiet)
      .flatMap(([, checks]) => checks),
  );
}

/** The rows without those of a check Error Prone crashes on somewhere in the same compile pass. */
export function withoutCrashed<Row extends { readonly rule: string; readonly file: string }>(
  rows: readonly Row[],
  crashes: ReadonlyMap<string, readonly string[]>,
  unsuppressed: ReadonlySet<string>,
): Row[] {
  const main = crashedIn(crashes, unsuppressed, false);
  const quiet = crashedIn(crashes, unsuppressed, true);
  return rows.filter(({ rule, file }) => !(unsuppressed.has(file) ? quiet : main).has(rule));
}

/** The messages of the `_LombokRewrite` rows: each names the Lombok feature that rewrites written code in a file. */
export function lombokRewriteNotes(report: unknown): string[] {
  return ruleMessages(report, LOMBOK_REWRITE);
}

/**
 * For each file where Lombok rewrites written code (a `_LombokRewrite` row), every check the engine ran: the engine
 * does not model the rewrite there, so Error Prone checks the file.
 */
export function lombokRewritesOf(
  report: unknown,
  checks: readonly string[],
): ReadonlyMap<string, readonly string[]> {
  const files = listOf(fieldOf(report, FINDINGS))
    .map(engineFindingOf)
    .filter(({ rule }) => rule === LOMBOK_REWRITE)
    .map(({ file }) => file);
  return new Map(files.map((file) => [file, checks] as const));
}

/** The checks handed back per file by either source. */
export function joinedHandBacks(
  first: ReadonlyMap<string, readonly string[]>,
  second: ReadonlyMap<string, readonly string[]>,
): ReadonlyMap<string, readonly string[]> {
  const joined = new Map<string, readonly string[]>(first);
  for (const [file, checks] of second) {
    joined.set(file, [...new Set([...(joined.get(file) ?? []), ...checks])]);
  }
  return joined;
}

function javacWarningsFailRecompile(head: readonly string[]): boolean {
  return projectArguments(head).some(
    (argument) =>
      argument === '-Werror' || (argument.startsWith('-Xlint') && argument !== '-Xlint:none'),
  );
}

/**
 * For each file, the recompiled checks whose suggestions go back to Error Prone because warnings decide them.
 * Error Prone keeps such a fix only when a recompile of the whole source set with it stays below 100 warnings
 * and, with `-Werror`, gives no warning at all; javac's lint warnings over all files are outside what the
 * engine models, so these stay with Error Prone.
 */
export function recompiledHandBacks(
  { head }: ArgumentSet,
  rows: readonly EngineRow[],
): ReadonlyMap<string, readonly string[]> {
  const back = new Map<string, string[]>();
  if (javacWarningsFailRecompile(head)) {
    const suggesting = rows.filter(
      ({ rule, message }) =>
        CHECKS_SUGGESTING_ONLY_IF_FIX_RECOMPILES.has(rule) && message.includes(SUGGESTION),
    );
    for (const { rule, file } of suggesting) {
      back.set(file, [...new Set([...(back.get(file) ?? []), rule])]);
    }
  }
  return back;
}

function slashed(file: string): string {
  return file.split(path.sep).join('/');
}

function rowsOf(
  report: unknown,
  checks: readonly string[],
  generated: readonly string[],
): EngineRow[] {
  const wanted = new Set(checks);
  const skipped = generated.map((root) => `${slashed(root)}/`);
  return listOf(fieldOf(report, FINDINGS))
    .map((row) => ({
      ...engineFindingOf(row),
      classAnnotations: textsOf(fieldOf(row, 'arguments')),
    }))
    .filter(({ rule }) => wanted.has(rule))
    .filter(({ file }) => !skipped.some((root) => slashed(file).includes(root)));
}

export type RowContext = {
  readonly set: ArgumentSet;
  readonly plan: SourceSetPlan;
  readonly lombokOff: readonly string[];
  readonly excluded: (file: string) => boolean;
};

/**
 * Drops the rows Error Prone's runner would not report or reports itself: rows in files the project excludes, a check
 * Error Prone still runs in the files it compiles, and its Lombok checks under a `lombok.config` that turns off
 * `@SuppressWarnings`.
 */
export function keptRows(
  rows: readonly EngineRow[],
  { set, plan, lombokOff, excluded }: RowContext,
): EngineRow[] {
  const unsuppressed = lombokUnsuppressed(set.sources);
  const compiled = new Set(plan.kind === 'narrowed' ? plan.files : []);
  const rerun = new Set(plan.kind === 'narrowed' ? plan.checks : []);
  return rows.filter(
    ({ rule, file }) =>
      !(
        excluded(file) ||
        (compiled.has(file) && (rerun.has(rule) || NOT_DISABLEABLE.has(rule))) ||
        (lombokOff.includes(rule) && unsuppressed.has(file))
      ),
  );
}

export function survivingRows(
  report: unknown,
  checks: {
    readonly selected: readonly string[];
    readonly remaining: readonly string[];
    readonly roots: readonly string[];
  },
  passes: LombokPasses,
): {
  readonly crashes: ReadonlyMap<string, readonly string[]>;
  readonly found: EngineRow[];
  readonly withCrashed: EngineRow[];
} {
  const crashes = crashesOf(report, [...checks.selected, ...checks.remaining], passes);
  const withCrashed = rowsOf(report, checks.selected, checks.roots);
  return { crashes, found: withoutCrashed(withCrashed, crashes, passes.unsuppressed), withCrashed };
}

/** Every check for each file the engine could not parse. */
export function unreadHandBacks(
  report: unknown,
  checks: readonly string[],
): ReadonlyMap<string, readonly string[]> {
  return new Map(textsOf(fieldOf(report, 'syntaxErrorFiles')).map((file) => [file, checks]));
}

/** The engine's answers without those for the given files. */
export function withoutFiles(
  answers: ReadonlyMap<string, readonly string[]>,
  files: ReadonlyMap<string, readonly string[]>,
): ReadonlyMap<string, readonly string[]> {
  return new Map([...answers].filter(([file]) => !files.has(file)));
}
