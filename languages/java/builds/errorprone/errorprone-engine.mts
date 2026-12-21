import { existsSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { engineReadsJdk, findEngine } from '../../../../shared/engine/engine-binary.mts';
import type {
  EngineEnvironment as Environment,
  EngineRun,
} from '../../../../shared/engine/engine-run.mts';
import { engineArguments, writeInputs } from './engine-inputs.mts';
import { fieldOf, parseJson, textsOf } from '../../../../shared/values/readers.mts';
import {
  runSets,
  setsLaunch,
  type ErrorProneHooks,
  type SetRecorder,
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
import {
  diagnosticsFrom,
  engineSetOf,
  type EngineSet,
  type Selected,
} from './sets/set-diagnostics.mts';
import { wholeRecordOfFile } from './skip/plan-record.mts';
import { remainingChecks } from './skip/source-set-plan.mts';
import { javaReport } from '../../../../shared/engine/report/engine-report.mts';

export type ErrorProneEnginePlan = {
  readonly reportDir: string;
  readonly argumentFiles: readonly string[];
  readonly javaHome: string;
};
export const PLAN_RECORD = 'errorprone-plan.json';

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

export type ReportCall = {
  readonly argumentList: readonly string[];
  readonly read: (run: EngineRun) => unknown;
};

/** The engine arguments of one source set's Error Prone call, and how its run becomes the Java report. */
export function reportCall(
  { file, head, sources, checks, packages, remaining, levels }: Selected,
  { javaHome }: Pick<Setting, 'javaHome'>,
): ReportCall {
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
  return {
    argumentList: withSettings(listed, settings),
    read: ({ status, stderr }) => {
      if (status !== 0) {
        throw new Error(stderr.trim());
      }
      return javaReport(parseJson(readFileSync(report, 'utf8')));
    },
  };
}

function startReport(selected: Selected, setting: Setting): () => unknown {
  const { argumentList, read } = reportCall(selected, setting);
  const wait = setting.launch(argumentList, {
    binary: setting.binary,
    environment: setting.environment,
  });
  return () => read(wait());
}

/** The checks one source set's engine call selected: nothing when the set is compiled whole instead. */
export function selectionOf(
  file: string,
  setting: SetRecorder,
): { readonly engineSet: EngineSet; readonly selected: Selected } | undefined {
  const engineSet = engineSetOf(file, setting);
  if (engineSet === undefined) {
    return undefined;
  }
  const { set, levels } = engineSet;
  const checks = engineChecksFor(set, levels);
  const remaining = remainingChecks(set, checks.checks, levels);
  return { engineSet, selected: { file, ...set, ...checks, remaining, levels } };
}

function startDiagnostics(file: string, setting: Setting): () => EngineDiagnostic[] {
  const chosen = selectionOf(file, setting);
  if (chosen === undefined) {
    return () => [];
  }
  const collect = startReport(chosen.selected, setting);
  return () => diagnosticsFrom(collect(), chosen, setting);
}

export function recordedWhole(
  plan: ErrorProneEnginePlan,
  { reason, planFile }: { reason: string; planFile: string },
  log: ErrorProneHooks['log'],
): void {
  const unrun = plan.argumentFiles.map((file) => wholeRecordOfFile(file, reason));
  log?.write(`nitpicker: Error Prone compiles every source set whole: ${reason}\n`);
  writeFileSync(planFile, JSON.stringify(unrun));
}

export type EngineRunFiles = {
  readonly reportFile: string;
  readonly planFile: string;
  readonly binary: string;
};

/** What a run of the engine needs, or `undefined` once every source set is recorded as compiled whole. */
export function engineRunFilesOf(
  plan: ErrorProneEnginePlan,
  environment: Environment,
  log: ErrorProneHooks['log'],
): EngineRunFiles | undefined {
  const reportFile = path.join(plan.reportDir, ENGINE_REPORT);
  const planFile = path.join(plan.reportDir, PLAN_RECORD);
  rmSync(reportFile, { force: true });
  const binary = findEngine(environment);
  if (binary === undefined || !engineReadsJdk(plan.javaHome)) {
    const reason = binary === undefined ? 'no engine' : 'no jmods or lib/modules';
    recordedWhole(plan, { reason, planFile }, log);
    return undefined;
  }
  return { reportFile, planFile, binary };
}

/**
 * Runs the engine's Error Prone checks per arguments file and writes its rows to `errorprone-engine.json`, and
 * the plan of every arguments file with its reason to `errorprone-plan.json` beside it, so the reason Error Prone
 * starts can be read after the run. The Java report turns the plan file into one run note per source set.
 * The source sets start as `setsLaunch` says: one `java-module` process for the sets that share build-wide
 * settings, or one call per set; the files keep arguments-file order. The sets read a class path jar they have in
 * common once for the whole build, through the jar facts.
 */
export function errorProneOnEngine(
  plan: ErrorProneEnginePlan,
  environment: Environment,
  hooks: ErrorProneHooks = {},
): void {
  const files = engineRunFilesOf(plan, environment, hooks.log);
  if (files === undefined) {
    return;
  }
  const { reportFile, planFile, binary } = files;
  const { launch, width } = setsLaunch(plan.argumentFiles.length, hooks);
  const shared = { binary, javaHome: plan.javaHome, environment, launch };
  const sets = runSets(plan.argumentFiles, shared, { ...hooks, start: startDiagnostics, width });
  writeFileSync(reportFile, JSON.stringify(sets.flatMap((set) => set.diagnostics)));
  writeFileSync(planFile, JSON.stringify(sets.flatMap((set) => set.records)));
}

/** The arguments files that still list sources for Error Prone after the engine step. */
export function argumentFilesToCompile(argumentFiles: readonly string[]): string[] {
  return argumentFiles.filter(
    (file) => argumentSetOf(readFileSync(file, 'utf8')).sources.length > 0,
  );
}
