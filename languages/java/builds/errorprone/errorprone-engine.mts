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

function recordedWhole(
  plan: ErrorProneEnginePlan,
  { reason, planFile }: { reason: string; planFile: string },
  log: ErrorProneHooks['log'],
): void {
  const unrun = plan.argumentFiles.map((file) => wholeRecordOfFile(file, reason));
  log?.write(`nitpicker: Error Prone compiles every source set whole: ${reason}\n`);
  writeFileSync(planFile, JSON.stringify(unrun));
}

/**
 * Runs the engine's Error Prone checks per arguments file and writes its rows to `errorprone-engine.json`, and
 * the plan of every arguments file with its reason to `errorprone-plan.json` beside it, so the reason Error Prone
 * starts can be read after the run. The Java report turns the plan file into one run note per source set.
 * The source sets start as `setsLaunch` says: one `java-module` process for the sets that share build-wide
 * settings, or one call per set; the files keep arguments-file order. The sets share one `archiveLookup`, so a
 * class path jar they have in common is read once for the run and never after it.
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
    recordedWhole(plan, { reason, planFile }, hooks.log);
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
