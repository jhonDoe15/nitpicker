import { existsSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { engineReadsJdk, findEngine } from '../../../../shared/engine/engine-binary.mts';
import {
  runEngineSync,
  type EngineCall,
  type EngineEnvironment as Environment,
  type EngineHooks,
} from '../../../../shared/engine/engine-run.mts';
import { engineArguments, writeInputs } from './engine-inputs.mts';
import { fieldOf, parseJson, textsOf } from '../../../../shared/values/readers.mts';
import {
  argumentSetOf,
  generatedRoots,
  lombokVersions,
  ownClasses,
  ownPackages,
  runsProcessors,
  type ArgumentSet,
  withSettings,
  writeRunFile,
} from './engine-arguments.mts';
import {
  engineChecksFor,
  NULL_AWAY,
  sourceSetLevels,
  wholeReason,
  type EngineChecks,
} from './engine-checks.mts';
import {
  diagnosticsOf as engineDiagnostics,
  ENGINE_REPORT,
  type EngineDiagnostic,
} from './engine-diagnostics.mts';
import type { CheckLevels } from './options/check-levels.mts';
import { narrowedFlags } from './options/narrowed-flags.mts';
import { excludedFile, quietInGeneratedCode } from './options/project-options.mts';
import { lombokOff } from './options/runner-levels.mts';
import { lombokUnsuppressed } from './skip/runner-checks.mts';
import {
  handBackOf,
  joinedHandBacks,
  keptRows,
  lombokRewriteNotes,
  lombokRewritesOf,
  mayReportOf,
  recompiledHandBacks,
  survivingRows,
} from './skip/plan-rows.mts';
import { auditArguments, contextRoots, rewrittenOf } from './processors/processor-sources.mts';
import {
  planRecord,
  wholeRecord,
  wholeRecordOfFile,
  type PlanRecord,
} from './skip/plan-record.mts';
import {
  plannedArguments,
  planLine,
  remainingChecks,
  sourceSetPlan,
  type SourceSetPlan,
} from './skip/source-set-plan.mts';
import { javaReport } from '../../../../shared/engine/report/engine-report.mts';

export type ErrorProneEnginePlan = {
  readonly reportDir: string;
  readonly argumentFiles: readonly string[];
  readonly javaHome: string;
};
type Setting = EngineCall & {
  readonly javaHome: string;
  readonly records: PlanRecord[];
  readonly log?: { write(text: string): unknown } | undefined;
};
type Selected = EngineChecks &
  ArgumentSet & {
    readonly file: string;
    readonly remaining: readonly string[];
    readonly levels: CheckLevels;
  };

const PLAN_RECORD = 'errorprone-plan.json';

export function errorPronePlanOf(plan: unknown): ErrorProneEnginePlan {
  return {
    reportDir: String(fieldOf(plan, 'reportDir')),
    argumentFiles: textsOf(fieldOf(plan, 'argumentFiles')),
    javaHome: String(fieldOf(plan, 'javaHome')),
  };
}

export function javaHomeOf(java: string): string {
  return path.isAbsolute(java) && existsSync(java)
    ? path.dirname(path.dirname(realpathSync(java)))
    : '';
}

function engineReport(
  { file, head, sources, checks, packages, remaining, levels }: Selected,
  { binary, javaHome, environment, run }: Setting,
): unknown {
  const inputs = writeInputs(file, head, sources);
  const report = `${file}.engine-report.json`;
  rmSync(report, { force: true });
  const [lombokVersion] = lombokVersions(head);
  const classes = `${file}.engine-classes.txt`;
  const quiet = quietInGeneratedCode(head, checks, levels);
  if (lombokVersion !== undefined) {
    writeFileSync(classes, ownClasses(head).join('\n'));
  }
  const runFile = writeRunFile(file, checks, remaining);
  const settings = [
    ...['--run', runFile],
    ...(checks.includes(NULL_AWAY) ? ['--nullaway-packages', packages.join(',')] : []),
    ...['--checkreturnvalue-packages', ownPackages(ownClasses(head)).join(',')],
    ...(runsProcessors(head) ? [] : ['--synthetic-parameter-names']),
    ...(quiet === undefined ? [] : ['--errorprone-quiet-generated', quiet]),
    ...auditArguments(head, sources),
    ...['--jdk', javaHome],
  ];
  const listed = engineArguments({ head, lombokVersion }, { ...inputs, classes }, report);
  const { status, stderr } = run(withSettings(listed, settings), { binary, environment });
  if (status !== 0) {
    throw new Error(stderr.trim());
  }
  return javaReport(parseJson(readFileSync(report, 'utf8')));
}

type Planned = {
  readonly set: ArgumentSet;
  readonly plan: SourceSetPlan;
  readonly levels: CheckLevels;
};

function writePlan(file: string, { set, plan, levels }: Planned): void {
  const flags = plan.kind === 'narrowed' ? narrowedFlags(set.head, plan.checks, levels) : [];
  writeFileSync(file, plannedArguments(set, plan, flags));
}

function announcePlan(file: string, planned: Planned & { name: string }, setting: Setting): void {
  const { set, plan, name } = planned;
  writePlan(file, planned);
  setting.records.push(planRecord(name, set, plan));
  setting.log?.write(planLine(name, set, plan));
}

function unreadHandBacks(
  report: unknown,
  checks: readonly string[],
): ReadonlyMap<string, readonly string[]> {
  return new Map(textsOf(fieldOf(report, 'syntaxErrorFiles')).map((file) => [file, checks]));
}

function withoutFiles(
  answers: ReadonlyMap<string, readonly string[]>,
  files: ReadonlyMap<string, readonly string[]>,
): ReadonlyMap<string, readonly string[]> {
  return new Map([...answers].filter(([file]) => !files.has(file)));
}

type EngineSet = {
  readonly set: ArgumentSet;
  readonly name: string;
  readonly levels: CheckLevels;
};

function engineSetOf(file: string, setting: Setting): EngineSet | undefined {
  const text = new TextDecoder('utf-8', { fatal: true }).decode(readFileSync(file));
  const set = argumentSetOf(text);
  const name = path.basename(file, '.args');
  const levels = sourceSetLevels(set);
  const whole = wholeReason(set, levels);
  if (whole !== undefined) {
    setting.log?.write(`nitpicker: Error Prone compiles ${name} whole: ${whole}\n`);
    setting.records.push(wholeRecord(name, set.sources.length, whole));
  } else if (set.sources.length === 0) {
    setting.records.push(planRecord(name, set, { kind: 'none' }));
  }
  return whole !== undefined || levels === undefined || set.sources.length === 0
    ? undefined
    : { set, name, levels };
}

function unreportedRoots(set: ArgumentSet): string[] {
  return [...generatedRoots(set.head), ...contextRoots(set.head, set.sources)];
}

function changedClass(report: unknown, { set, name }: EngineSet, setting: Setting): boolean {
  const [rewritten] = rewrittenOf(report);
  if (rewritten !== undefined) {
    const reason = `a class file does not match its source (${rewritten})`;
    setting.log?.write(`nitpicker: Error Prone compiles ${name} whole: ${reason}\n`);
    setting.records.push(wholeRecord(name, set.sources.length, reason));
  }
  return rewritten !== undefined;
}

function loggedRewrites(
  report: unknown,
  { name, checks }: { name: string; checks: readonly string[] },
  setting: Setting,
): ReturnType<typeof lombokRewritesOf> {
  const [feature] = lombokRewriteNotes(report);
  const rewrites = lombokRewritesOf(report, checks);
  if (feature !== undefined) {
    const files = `${String(rewrites.size)} files of ${name}`;
    setting.log?.write(
      `nitpicker: Error Prone checks ${files} where Lombok rewrites written code (${feature})\n`,
    );
  }
  return rewrites;
}

function diagnosticsOf(file: string, setting: Setting): EngineDiagnostic[] {
  const engineSet = engineSetOf(file, setting);
  if (engineSet === undefined) {
    return [];
  }
  const { set, name, levels } = engineSet;
  const selected = engineChecksFor(set, levels);
  const remaining = remainingChecks(set, selected.checks, levels);
  const report = engineReport({ file, ...set, ...selected, remaining, levels }, setting);
  const unread = unreadHandBacks(report, selected.checks);
  if (changedClass(report, engineSet, setting)) {
    return [];
  }
  const passes = {
    unsuppressed: lombokUnsuppressed(set.sources),
    lombokOff: lombokOff(set.head, true),
    excluded: excludedFile(set.head),
  };
  const { crashes, found } = survivingRows(
    report,
    { selected: selected.checks, remaining, roots: unreportedRoots(set) },
    passes,
  );
  const plan = sourceSetPlan(set, remaining, {
    mayReport: withoutFiles(mayReportOf(report), unread),
    handedBack: joinedHandBacks(
      joinedHandBacks(joinedHandBacks(handBackOf(report), unread), recompiledHandBacks(set, found)),
      joinedHandBacks(loggedRewrites(report, { name, checks: selected.checks }, setting), crashes),
    ),
  });
  announcePlan(file, { set, plan, levels, name }, setting);
  return engineDiagnostics(
    keptRows(found, { set, plan, lombokOff: passes.lombokOff, excluded: passes.excluded }),
  );
}

/**
 * Runs the engine's Error Prone checks per arguments file and writes its rows to `errorprone-engine.json`, and
 * the plan of every arguments file with its reason to `errorprone-plan.json` beside it, so the reason Error Prone
 * starts can be read after the run. The Java report turns the plan file into one run note per source set.
 */
export function errorProneOnEngine(
  plan: ErrorProneEnginePlan,
  environment: Environment,
  { run = (argumentList, options) => runEngineSync(argumentList, options), log }: EngineHooks = {},
): void {
  const reportFile = path.join(plan.reportDir, ENGINE_REPORT);
  const planFile = path.join(plan.reportDir, PLAN_RECORD);
  rmSync(reportFile, { force: true });
  const binary = findEngine(environment);
  if (binary === undefined || !engineReadsJdk(plan.javaHome)) {
    const reason = binary === undefined ? 'no engine' : 'no jmods or lib/modules';
    const unrun = plan.argumentFiles.map((file) => wholeRecordOfFile(file, reason));
    log?.write(`nitpicker: Error Prone compiles every source set whole: ${reason}\n`);
    writeFileSync(planFile, JSON.stringify(unrun));
    return;
  }
  const records: PlanRecord[] = [];
  const setting = { binary, javaHome: plan.javaHome, environment, run, log, records };
  const diagnostics = plan.argumentFiles.flatMap((file) => {
    try {
      return diagnosticsOf(file, setting);
    } catch (error) {
      const reason = error instanceof Error ? error.message : String(error);
      log?.write(
        `nitpicker: the engine did not run its Error Prone checks, Error Prone runs them: ${reason}\n`,
      );
      records.push(wholeRecordOfFile(file, reason));
      return [];
    }
  });
  writeFileSync(reportFile, JSON.stringify(diagnostics));
  writeFileSync(planFile, JSON.stringify(records));
}

/** The arguments files that still list sources for Error Prone after the engine step. */
export function argumentFilesToCompile(argumentFiles: readonly string[]): string[] {
  return argumentFiles.filter(
    (file) => argumentSetOf(readFileSync(file, 'utf8')).sources.length > 0,
  );
}
