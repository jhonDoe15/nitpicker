import { existsSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { engineReadsJdk, findEngine } from '../../../../shared/engine/engine-binary.mts';
import type { EngineEnvironment as Environment } from '../../../../shared/engine/engine-run.mts';
import { engineArguments, writeInputs } from './engine-inputs.mts';
import { fieldOf, parseJson, textsOf } from '../../../../shared/values/readers.mts';
import {
  runSets,
  setsLaunch,
  type ErrorProneHooks,
  type SetSetting as Setting,
} from './engine-sets.mts';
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
import { narrowedPlan } from './options/narrowed-flags.mts';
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
  unreadHandBacks,
  withoutFiles,
} from './skip/plan-rows.mts';
import { auditArguments, contextRoots, rewrittenOf } from './processors/processor-sources.mts';
import { planRecord, wholeRecord, wholeRecordOfFile } from './skip/plan-record.mts';
import { announceHandBacks, compilesHandBacks, withoutHandedBack } from './skip/hand-back-plan.mts';
import {
  handBackChecks,
  plannedArguments,
  planLine,
  remainingChecks,
  sourceSetPlan,
  type SourceSetPlan,
} from './skip/source-set-plan.mts';
import { javaReport } from '../../../../shared/engine/report/engine-report.mts';
import { archiveLookup, type EntryHolds } from '../spotbugs/processors/processor-entries.mts';

export type ErrorProneEnginePlan = {
  readonly reportDir: string;
  readonly argumentFiles: readonly string[];
  readonly javaHome: string;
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

function startReport(
  { file, head, sources, checks, packages, remaining, levels }: Selected,
  { binary, javaHome, environment, launch }: Setting,
): () => unknown {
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
  const wait = launch(withSettings(listed, settings), { binary, environment });
  return () => {
    const { status, stderr } = wait();
    if (status !== 0) {
      throw new Error(stderr.trim());
    }
    return javaReport(parseJson(readFileSync(report, 'utf8')));
  };
}

type Planned = {
  readonly set: ArgumentSet;
  readonly plan: SourceSetPlan;
  readonly levels: CheckLevels;
};

function announcePlan(
  file: string,
  planned: Planned & { name: string },
  setting: Setting,
): SourceSetPlan {
  const { set, name } = planned;
  const { plan, flags } = narrowedPlan(set.head, planned.plan, planned.levels);
  writeFileSync(file, plannedArguments(set, plan, flags));
  setting.records.push(planRecord(name, set, plan, planned.plan));
  setting.log.write(planLine(name, set, plan));
  return plan;
}

type EngineSet = {
  readonly set: ArgumentSet;
  readonly name: string;
  readonly levels: CheckLevels;
};

function engineSetOf(file: string, setting: Setting, holds: EntryHolds): EngineSet | undefined {
  const text = new TextDecoder('utf-8', { fatal: true }).decode(readFileSync(file));
  const set = argumentSetOf(text);
  const name = path.basename(file, '.args');
  const levels = sourceSetLevels(set, holds);
  const whole = wholeReason(set, levels);
  if (whole !== undefined) {
    setting.log.write(`nitpicker: Error Prone compiles ${name} whole: ${whole}\n`);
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
    setting.log.write(`nitpicker: Error Prone compiles ${name} whole: ${reason}\n`);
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
    setting.log.write(
      `nitpicker: Error Prone checks ${files} where Lombok rewrites written code (${feature})\n`,
    );
  }
  return rewrites;
}

function diagnosticsFrom(
  report: unknown,
  { engineSet, selected }: { engineSet: EngineSet; selected: Selected },
  setting: Setting,
): EngineDiagnostic[] {
  const { set, name, levels } = engineSet;
  const { file, remaining } = selected;
  const unread = unreadHandBacks(report, selected.checks);
  if (changedClass(report, engineSet, setting)) {
    return [];
  }
  const passes = {
    unsuppressed: lombokUnsuppressed(set.sources),
    lombokOff: lombokOff(set.head, true),
    excluded: excludedFile(set.head),
  };
  const { crashes, found, withCrashed } = survivingRows(
    report,
    { selected: selected.checks, remaining, roots: unreportedRoots(set) },
    passes,
  );
  const mayReport = withoutFiles(mayReportOf(report), unread);
  const handedBack = joinedHandBacks(
    joinedHandBacks(joinedHandBacks(handBackOf(report), unread), recompiledHandBacks(set, found)),
    joinedHandBacks(loggedRewrites(report, { name, checks: selected.checks }, setting), crashes),
  );
  const rows = { lombokOff: passes.lombokOff, excluded: passes.excluded };
  const asked = sourceSetPlan(set, remaining, { mayReport });
  const back = handBackChecks(set, handedBack);
  if (asked.kind === 'none' && back.size > 0 && !compilesHandBacks(setting.environment)) {
    announceHandBacks(file, { set, name, back }, setting);
    const kept = withoutHandedBack(withCrashed, back);
    return engineDiagnostics(keptRows(kept, { set, plan: asked, ...rows }));
  }
  const plan = sourceSetPlan(set, remaining, { mayReport, handedBack });
  const run = announcePlan(file, { set, plan, levels, name }, setting);
  return engineDiagnostics(keptRows(found, { set, plan: run, ...rows }));
}

function startDiagnostics(holds: EntryHolds) {
  return (file: string, setting: Setting): (() => EngineDiagnostic[]) => {
    const engineSet = engineSetOf(file, setting, holds);
    if (engineSet === undefined) {
      return () => [];
    }
    const { set, levels } = engineSet;
    const checks = engineChecksFor(set, levels);
    const remaining = remainingChecks(set, checks.checks, levels);
    const selected = { file, ...set, ...checks, remaining, levels };
    const collect = startReport(selected, setting);
    return () => diagnosticsFrom(collect(), { engineSet, selected }, setting);
  };
}

/**
 * Runs the engine's Error Prone checks per arguments file and writes its rows to `errorprone-engine.json`, and
 * the plan of every arguments file with its reason to `errorprone-plan.json` beside it, so the reason Error Prone
 * starts can be read after the run. The Java report turns the plan file into one run note per source set.
 * The source sets start as `setsLaunch` says: one `java-module` process for the sets that share build-wide
 * settings, or one call per set; the files keep arguments-file order. The sets share one `archiveLookup`, so a class path jar they have in common is read once for the run and never after it.
 */
export function errorProneOnEngine(
  plan: ErrorProneEnginePlan,
  environment: Environment,
  hooks: ErrorProneHooks = {},
): void {
  const reportFile = path.join(plan.reportDir, ENGINE_REPORT);
  const planFile = path.join(plan.reportDir, PLAN_RECORD);
  rmSync(reportFile, { force: true });
  const binary = findEngine(environment);
  if (binary === undefined || !engineReadsJdk(plan.javaHome)) {
    const reason = binary === undefined ? 'no engine' : 'no jmods or lib/modules';
    const unrun = plan.argumentFiles.map((file) => wholeRecordOfFile(file, reason));
    hooks.log?.write(`nitpicker: Error Prone compiles every source set whole: ${reason}\n`);
    writeFileSync(planFile, JSON.stringify(unrun));
    return;
  }
  const { launch, width } = setsLaunch(plan.argumentFiles.length, hooks);
  const shared = { binary, javaHome: plan.javaHome, environment, launch };
  const start = startDiagnostics(archiveLookup());
  const sets = runSets(plan.argumentFiles, shared, { ...hooks, start, width });
  writeFileSync(reportFile, JSON.stringify(sets.flatMap((set) => set.diagnostics)));
  writeFileSync(planFile, JSON.stringify(sets.flatMap((set) => set.records)));
}

/** The arguments files that still list sources for Error Prone after the engine step. */
export function argumentFilesToCompile(argumentFiles: readonly string[]): string[] {
  return argumentFiles.filter(
    (file) => argumentSetOf(readFileSync(file, 'utf8')).sources.length > 0,
  );
}
