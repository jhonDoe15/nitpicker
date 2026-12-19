import { existsSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { engineReadsJdk, findEngine } from '../../../../shared/engine/engine-binary.mts';
import type {
  EngineEnvironment as Environment,
  EngineLog,
} from '../../../../shared/engine/engine-run.mts';
import type { EngineSteps } from '../../../../shared/engine/module/engine-steps.mts';
import { engineArguments, writeInputs } from './engine-inputs.mts';
import { fieldOf, parseJson, textsOf } from '../../../../shared/values/readers.mts';
import {
  errorProneSteps,
  runSets,
  setsLaunch,
  type ErrorProneHooks,
  type SetOutcome,
  type SetSetting,
  type SetShared,
  type SetSteps,
} from './engine-sets.mts';
import {
  argumentSetOf,
  lombokVersions,
  ownClasses,
  ownPackages,
  runsProcessors,
  withSettings,
  writeRunFile,
} from './engine-arguments.mts';
import { engineChecksFor, NULL_AWAY } from './engine-checks.mts';
import { ENGINE_REPORT, type EngineDiagnostic } from './engine-diagnostics.mts';
import { quietInGeneratedCode } from './options/project-options.mts';
import { auditArguments } from './processors/processor-sources.mts';
import { diagnosticsFrom, engineSetOf, type Selected } from './sets/set-diagnostics.mts';
import { wholeRecordOfFile } from './skip/plan-record.mts';
import { remainingChecks } from './skip/source-set-plan.mts';
import { javaReport } from '../../../../shared/engine/report/engine-report.mts';
import { archiveLookup, type EntryHolds } from '../spotbugs/processors/processor-entries.mts';

export type ErrorProneEnginePlan = {
  readonly reportDir: string;
  readonly argumentFiles: readonly string[];
  readonly javaHome: string;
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

function* reportSteps(
  { file, head, sources, checks, packages, remaining, levels }: Selected,
  { binary, javaHome, environment }: SetShared,
): EngineSteps<unknown> {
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
  const { status, stderr } = yield {
    argumentList: withSettings(listed, settings),
    binary,
    environment,
  };
  if (status !== 0) {
    throw new Error(stderr.trim());
  }
  return javaReport(parseJson(readFileSync(report, 'utf8')));
}

function diagnosticsSteps(holds: EntryHolds): SetSteps {
  return function* setDiagnostics(
    file: string,
    setting: SetSetting,
  ): EngineSteps<EngineDiagnostic[]> {
    const engineSet = engineSetOf(file, setting, holds);
    if (engineSet === undefined) {
      return [];
    }
    const { set, levels } = engineSet;
    const checks = engineChecksFor(set, levels);
    const remaining = remainingChecks(set, checks.checks, levels);
    const selected = { file, ...set, ...checks, remaining, levels };
    const report = yield* reportSteps(selected, setting);
    return diagnosticsFrom(report, { engineSet, selected }, setting);
  };
}

function recordedWhole(
  plan: ErrorProneEnginePlan,
  { reason, planFile }: { reason: string; planFile: string },
  log: EngineLog | undefined,
): void {
  const unrun = plan.argumentFiles.map((file) => wholeRecordOfFile(file, reason));
  log?.write(`nitpicker: Error Prone compiles every source set whole: ${reason}\n`);
  writeFileSync(planFile, JSON.stringify(unrun));
}

/**
 * The engine step of every arguments file of a plan as one family each (see `errorProneSteps`), sharing one
 * `archiveLookup`, so a class path jar the sets have in common is read once for the run and never after it. When
 * the engine cannot run them (no engine, or a JDK it cannot read), none: every set is then recorded whole in
 * `errorprone-plan.json` and Error Prone compiles them all. Hand the outcomes to `writeSetOutcomes`.
 */
export function errorProneSetSteps(
  plan: ErrorProneEnginePlan,
  environment: Environment,
  log?: EngineLog,
): EngineSteps<SetOutcome>[] | undefined {
  rmSync(path.join(plan.reportDir, ENGINE_REPORT), { force: true });
  const binary = findEngine(environment);
  if (binary === undefined || !engineReadsJdk(plan.javaHome)) {
    const reason = binary === undefined ? 'no engine' : 'no jmods or lib/modules';
    recordedWhole(plan, { reason, planFile: path.join(plan.reportDir, PLAN_RECORD) }, log);
    return undefined;
  }
  const shared = { binary, javaHome: plan.javaHome, environment };
  const steps = diagnosticsSteps(archiveLookup());
  return plan.argumentFiles.map((file) => errorProneSteps(file, shared, steps));
}

/**
 * Writes the rows of every set to `errorprone-engine.json` and their plans with the reasons to `errorprone-plan.json`
 * beside it, so the reason Error Prone starts can be read after the run, and the sets' log lines, in their order.
 * The Java report turns the plan file into one run note per source set.
 */
export function writeSetOutcomes(
  plan: ErrorProneEnginePlan,
  outcomes: readonly SetOutcome[],
  log?: EngineLog,
): void {
  for (const line of outcomes.flatMap((outcome) => outcome.lines)) {
    log?.write(line);
  }
  const reportFile = path.join(plan.reportDir, ENGINE_REPORT);
  writeFileSync(reportFile, JSON.stringify(outcomes.flatMap((set) => set.diagnostics)));
  const planFile = path.join(plan.reportDir, PLAN_RECORD);
  writeFileSync(planFile, JSON.stringify(outcomes.flatMap((set) => set.records)));
}

/**
 * Runs the engine's Error Prone checks per arguments file on their own (see `errorProneSetSteps`) and writes what
 * they found (see `writeSetOutcomes`). The source sets start as `setsLaunch` says: one `java-module` process for the
 * sets that share build-wide settings, or one call per set; the files keep arguments-file order.
 */
export function errorProneOnEngine(
  plan: ErrorProneEnginePlan,
  environment: Environment,
  hooks: ErrorProneHooks = {},
): void {
  const sets = errorProneSetSteps(plan, environment, hooks.log);
  if (sets === undefined) {
    return;
  }
  const { launch, width } = setsLaunch(sets.length, hooks);
  const { cpus, memory } = hooks;
  writeSetOutcomes(plan, runSets(sets, { launch, width, cpus, memory }), hooks.log);
}

/** The arguments files that still list sources for Error Prone after the engine step. */
export function argumentFilesToCompile(argumentFiles: readonly string[]): string[] {
  return argumentFiles.filter(
    (file) => argumentSetOf(readFileSync(file, 'utf8')).sources.length > 0,
  );
}
