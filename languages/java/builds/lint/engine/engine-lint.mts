import { existsSync, mkdirSync, readFileSync, rmSync } from 'node:fs';
import path from 'node:path';
import { engineReadsJdk, findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { filesEndingWith } from '../../../../../shared/filesystem.mts';
import {
  startEngine,
  writtenFile,
  type EngineEnvironment,
  type EngineStart,
} from '../../../../../shared/engine/engine-run.mts';
import { buildCallLaunch } from '../../../../../shared/engine/module/module-launch.mts';
import { isEngineReport } from '../../../../../shared/engine/report/engine-report.mts';
import {
  fieldOf,
  listOf,
  numberOr,
  parseJson,
  textOf,
  textsOf,
} from '../../../../../shared/values/readers.mts';
import type { LintPlan } from '../../typed/lint-plan.mts';
import { lintCompatible, lintCompiler } from '../../javac/javac-options.mts';
import { lombokVersionOf } from '../../spotbugs/spotbugs-lombok-version.mts';
import { lombokPath } from '../lint-arguments.mts';
import { posix } from '../../javac/lint-staging.mts';
import { engineLevel, unsupportedArgument } from './engine-options.mts';
import { javacHome, javacMajor, lintedCategories } from './lint-categories.mts';

export type EngineLint = {
  readonly warnings: string;
  readonly handed: readonly string[];
  readonly needed: readonly string[];
};
export type EngineLintHooks = {
  readonly environment: EngineEnvironment;
  readonly run?: EngineStart;
  readonly log: (text: string) => void;
};

const RULE = '_JavacLint';
const CAST = 'cast';
const NEEDED_CAST = 'needed-cast';
const NOT_ANSWERED = 'not-answered';
const WORK = 'engine-lint';
const REPORT = 'report.json';
const ENGINE_TIMEOUT_MS = 15 * 60 * 1000;
const FILES = 'files.txt';
const CLASSPATH = 'classpath.txt';
const MATCHED_JAVAC: ReadonlySet<number> = new Set([17, 21, 25]);

function matchedJavac(): string {
  const majors = [...MATCHED_JAVAC].map(String);
  return `${majors.slice(0, -1).join(', ')} and ${String(majors.at(-1))}`;
}

function inBuildSession(log: EngineLintHooks['log']): EngineStart {
  return (argumentList, { binary, environment, timeoutMs = ENGINE_TIMEOUT_MS }) => {
    const launch = buildCallLaunch((args, how) => startEngine(args, { ...how, timeoutMs }), {
      write: log,
    });
    return launch(argumentList, { binary, environment })();
  };
}

function lacksLombokClasses(plan: LintPlan): boolean {
  return (
    lombokPath(plan).length > 0 && filesEndingWith([plan.classDirectory], '.class').length === 0
  );
}

export function engineLintReason(plan: LintPlan): string | undefined {
  const home = javacHome(plan.javac);
  if (home === undefined || !engineReadsJdk(home)) {
    return `it cannot read the JDK of ${plan.javac}`;
  }
  const major = javacMajor(home);
  if (major === undefined || !MATCHED_JAVAC.has(major)) {
    const runs = major === undefined ? 'an unknown javac' : `javac ${String(major)}`;
    return `the lint compile runs ${runs}, and the engine matches javac ${matchedJavac()}`;
  }
  if (lacksLombokClasses(plan)) {
    return 'Lombok runs in the lint compile, and there are no class files with what it writes';
  }
  const unsupported = unsupportedArgument(lintCompatible(lintCompiler(plan).args));
  return unsupported === undefined
    ? undefined
    : `the compiler option ${unsupported} can change what javac reports`;
}

function warningLine(
  plan: LintPlan,
  finding: unknown,
  category = textOf(fieldOf(finding, 'rule')),
): string {
  const file = textOf(posix(path.relative(plan.reportRoot, textOf(fieldOf(finding, 'file')))));
  const line = String(fieldOf(finding, 'line'));
  return `${file}:${line}: warning: [${category}] ${textOf(fieldOf(finding, 'message'))}`;
}

function lombokArguments(plan: LintPlan): string[] {
  const lombok = lombokPath(plan);
  if (lombok.length === 0) {
    return [];
  }
  const version = lombokVersionOf(lombok);
  return [
    ...['--lombok', '--classes', plan.classDirectory],
    ...(version === undefined ? [] : ['--lombok-version', version]),
  ];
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
    ...lombokArguments(plan),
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

function answered(
  plan: LintPlan,
  report: unknown,
  { sources, home }: { sources: ReadonlySet<string>; home: string },
): EngineLint {
  const categories = lintedCategories(plan, numberOr(javacMajor(home), 0));
  const handed = new Set(
    listOf(fieldOf(report, 'handBacks'))
      .flatMap((entry) => handedFile(categories, entry))
      .filter((file) => sources.has(file)),
  );
  const findings = listOf(fieldOf(report, 'findings'));
  const warnings = findings
    .filter((row) => categories.has(textOf(fieldOf(row, 'rule'))))
    .filter((row) => !handed.has(textOf(fieldOf(row, 'file'))))
    .map((row) => `${warningLine(plan, row)}\n`)
    .join('');
  const needed = findings
    .filter((row) => fieldOf(row, 'rule') === NEEDED_CAST)
    .map((row) => warningLine(plan, row, CAST));
  return { warnings, handed: [...handed].sort((left, right) => left.localeCompare(right)), needed };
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
  return answered(plan, parsed, { sources: new Set(sources), home });
}

/**
 * Runs `_JavacLint` on the sources of a lint compile. Nothing comes back when the engine cannot stand in for javac
 * here: no engine, a javac or compiler option it does not match, or a failed run or report; the caller then runs
 * javac on all of them.
 */
export function engineLint(
  plan: LintPlan,
  sources: readonly string[],
  { environment, log, run = inBuildSession(log) }: EngineLintHooks,
): EngineLint | undefined {
  const binary = findEngine(environment);
  if (binary === undefined || sources.length === 0) {
    return undefined;
  }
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
      run,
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
