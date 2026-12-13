import { existsSync, mkdirSync, readFileSync, realpathSync, rmSync } from 'node:fs';
import path from 'node:path';
import { engineReadsJdk, findEngine } from '../../../../../shared/engine/engine-binary.mts';
import {
  runEngineSync,
  writtenFile,
  type EngineEnvironment,
  type EngineStart,
} from '../../../../../shared/engine/engine-run.mts';
import { isEngineReport } from '../../../../../shared/engine/report/engine-report.mts';
import {
  fieldOf,
  listOf,
  parseJson,
  textOf,
  textsOf,
} from '../../../../../shared/values/readers.mts';
import type { LintPlan } from '../../typed/lint-plan.mts';
import { lintCompatible, lintCompiler } from '../javac-options.mts';
import { lombokPath, MAIN_CATEGORIES } from '../lint-arguments.mts';
import { posix } from '../lint-staging.mts';
import { engineLevel, unsupportedArgument } from './engine-options.mts';

/** What the engine answers for the files of a lint compile: javac's warning lines, and the files left to javac. */
export type EngineLint = { readonly warnings: string; readonly handed: readonly string[] };
export type EngineLintHooks = {
  readonly environment?: EngineEnvironment;
  readonly run?: EngineStart;
  readonly log?: (text: string) => void;
};

const RULE = '_JavacLint';
const NOT_ANSWERED = 'not-answered';
const WORK = 'engine-lint';
const REPORT = 'report.json';
const ENGINE_TIMEOUT_MS = 15 * 60 * 1000;
const FILES = 'files.txt';
const CLASSPATH = 'classpath.txt';
/** The javac version whose warnings the engine matches line for line. */
const MATCHED_JAVAC = 21;
/** Categories javac prints with any `-Xlint` list. */
const ON_BY_DEFAULT = ['dep-ann', 'strictfp', 'synchronization', 'removal'];
const JAVA_VERSION = /^JAVA_VERSION="(?:1\.)?(\d+)/mu;

function javacHome(javac: string): string | undefined {
  return path.isAbsolute(javac) && existsSync(javac)
    ? path.dirname(path.dirname(realpathSync(javac)))
    : undefined;
}

function javacMajor(home: string): number | undefined {
  const release = path.join(home, 'release');
  const found = existsSync(release) ? JAVA_VERSION.exec(readFileSync(release, 'utf8')) : null;
  return found === null ? undefined : Number(found[1]);
}

/** The categories a lint compile of the plan prints. */
export function lintedCategories(plan: LintPlan): ReadonlySet<string> {
  const option =
    typeof plan['lintCategories'] === 'string' ? plan['lintCategories'] : MAIN_CATEGORIES;
  return new Set([...option.replace(/^-Xlint:/u, '').split(','), ...ON_BY_DEFAULT]);
}

/** Why the engine does not stand in for javac on this source set; nothing when it does. */
export function engineLintReason(plan: LintPlan): string | undefined {
  const home = javacHome(plan.javac);
  if (home === undefined || !engineReadsJdk(home)) {
    return `it cannot read the JDK of ${plan.javac}`;
  }
  const major = javacMajor(home);
  if (major !== MATCHED_JAVAC) {
    const runs = major === undefined ? 'an unknown javac' : `javac ${String(major)}`;
    return `the lint compile runs ${runs}, and the engine matches javac ${String(MATCHED_JAVAC)}`;
  }
  if (lombokPath(plan).length > 0) {
    return 'Lombok runs in the lint compile';
  }
  const unsupported = unsupportedArgument(lintCompatible(lintCompiler(plan).args));
  return unsupported === undefined
    ? undefined
    : `the compiler option ${unsupported} can change what javac reports`;
}

function warningLine(plan: LintPlan, finding: unknown): string {
  const file = textOf(posix(path.relative(plan.reportRoot, textOf(fieldOf(finding, 'file')))));
  const line = String(fieldOf(finding, 'line'));
  return `${file}:${line}: warning: [${textOf(fieldOf(finding, 'rule'))}] ${textOf(fieldOf(finding, 'message'))}\n`;
}

function engineArguments(
  plan: LintPlan,
  { sources, home, work }: { sources: readonly string[]; home: string; work: string },
): string[] {
  const lookup = [plan.classDirectory, ...plan.classpath].filter((entry) => existsSync(entry));
  return [
    ...[
      '--files',
      writtenFile(path.join(work, FILES), sources.map((file) => `${file}\n`).join('')),
    ],
    ...['--rules', RULE],
    ...['--classpath', writtenFile(path.join(work, CLASSPATH), lookup.join('\n'))],
    ...engineLevel(lintCompiler(plan)),
    ...['--encoding', plan.compiler.encoding ?? 'UTF-8'],
    ...['--jdk', home],
    ...['--out', path.join(work, REPORT)],
  ];
}

function handedFile(categories: ReadonlySet<string>, handBack: unknown): string[] {
  const answered = fieldOf(handBack, 'reason') === NOT_ANSWERED;
  const rules = textsOf(fieldOf(handBack, 'rules'));
  return !answered || rules.some((rule) => categories.has(rule))
    ? [textOf(fieldOf(handBack, 'file'))]
    : [];
}

/** The engine's answer for the files of a lint compile, in the categories the plan's compile prints. */
function answered(plan: LintPlan, report: unknown, sources: ReadonlySet<string>): EngineLint {
  const categories = lintedCategories(plan);
  const handed = new Set(
    listOf(fieldOf(report, 'handBacks'))
      .flatMap((entry) => handedFile(categories, entry))
      .filter((file) => sources.has(file)),
  );
  const warnings = listOf(fieldOf(report, 'findings'))
    .filter((row) => categories.has(textOf(fieldOf(row, 'rule'))))
    .filter((row) => !handed.has(textOf(fieldOf(row, 'file'))))
    .map((row) => warningLine(plan, row))
    .join('');
  return { warnings, handed: [...handed].sort((left, right) => left.localeCompare(right)) };
}

type EngineCall = {
  readonly binary: string;
  readonly environment: EngineEnvironment;
  readonly home: string;
  readonly work: string;
  readonly log: (text: string) => void;
  readonly run: EngineStart;
};

function ran(plan: LintPlan, sources: readonly string[], call: EngineCall): EngineLint | undefined {
  const { binary, environment, home, work, log, run } = call;
  rmSync(work, { recursive: true, force: true });
  mkdirSync(work, { recursive: true });
  const report = path.join(work, REPORT);
  const args = engineArguments(plan, { sources, home, work });
  const { status, stderr } = run(args, { binary, environment, timeoutMs: ENGINE_TIMEOUT_MS });
  if (status !== 0 || !existsSync(report)) {
    log(
      `nitpicker: the engine could not stand in for the javac lint compile, javac runs it: ${stderr.trim()}\n`,
    );
    return undefined;
  }
  const parsed: unknown = parseJson(readFileSync(report, 'utf8'));
  if (!isEngineReport(parsed)) {
    log(
      'nitpicker: the engine wrote a report nitpicker cannot read, javac runs the lint compile\n',
    );
    return undefined;
  }
  return answered(plan, parsed, new Set(sources));
}

/**
 * Runs `_JavacLint` on the sources of a lint compile. Nothing comes back when the engine cannot stand in for javac
 * here: no engine, a javac or compiler option it does not match, or a failed run or report; the caller then runs
 * javac on all of them.
 */
export function engineLint(
  plan: LintPlan,
  sources: readonly string[],
  hooks: EngineLintHooks = {},
): EngineLint | undefined {
  const environment = hooks.environment ?? process.env;
  const binary = findEngine(environment);
  if (binary === undefined || sources.length === 0) {
    return undefined;
  }
  const log = hooks.log ?? ((text: string) => process.stderr.write(text));
  const reason = engineLintReason(plan);
  const home = javacHome(plan.javac);
  if (reason !== undefined || home === undefined) {
    log(
      `nitpicker: the engine does not stand in for the javac lint compile, javac runs it: ${String(reason)}\n`,
    );
    return undefined;
  }
  const work = path.join(plan.cacheDirectory, WORK);
  try {
    return ran(plan, sources, {
      binary,
      environment,
      home,
      work,
      log,
      run: hooks.run ?? runEngineSync,
    });
  } catch (error) {
    log(
      `nitpicker: the engine could not stand in for the javac lint compile, javac runs it: ${String(error)}\n`,
    );
    return undefined;
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
}
