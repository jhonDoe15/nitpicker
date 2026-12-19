import { existsSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fieldOf, textsOf } from '../../../../shared/values/readers.mts';
import { findEngine } from '../../../../shared/engine/engine-binary.mts';
import { runSteps, type EngineSteps } from '../../../../shared/engine/module/engine-steps.mts';
import {
  type EngineEnvironment,
  type EngineHooks,
  type EngineLog,
} from '../../../../shared/engine/engine-run.mts';
import {
  clearEngineNotice,
  NO_ENGINE_REASON,
  noticeFor,
  writeEngineNotice,
} from '../../../../shared/engine/notices/engine-notices.mts';

export type StructureEnginePlan = {
  readonly structure: string;
  readonly classes: string;
  readonly projectDir: string;
  readonly roots: readonly string[];
};

export const STRUCTURE_ENGINE_LOG = 'structure-engine-log.txt';
const STRUCTURE_NAME = 'structure';
const ENGINE_USED = 'the engine wrote these reports\n';

export function structureEnginePlanOf(plan: unknown): StructureEnginePlan {
  return {
    structure: String(fieldOf(plan, STRUCTURE_NAME)),
    classes: String(fieldOf(plan, 'classes')),
    projectDir: String(fieldOf(plan, 'projectDir')),
    roots: textsOf(fieldOf(plan, 'roots')),
  };
}

function removeReports(plan: StructureEnginePlan): void {
  rmSync(plan.structure, { force: true });
  rmSync(plan.classes, { force: true });
}

function leftToJvm(plan: StructureEnginePlan, reason: string, log: EngineLog | undefined): boolean {
  removeReports(plan);
  writeFileSync(
    path.join(path.dirname(plan.structure), STRUCTURE_ENGINE_LOG),
    `StructureMetrics runs: ${reason}\n`,
  );
  log?.write(
    `nitpicker: the engine did not measure the structure, StructureMetrics does: ${reason}\n`,
  );
  return false;
}

const STRUCTURE_STEP = {
  step: STRUCTURE_NAME,
  tool: STRUCTURE_NAME,
  label: 'StructureMetrics',
  unchecked: 'The structure metrics (method size, nesting, complexity and the CRAP check)',
};
const LEFT_TO_JVM = 3;

function notChecked(plan: StructureEnginePlan, reason: string, failed: boolean): true {
  writeFileSync(plan.structure, '[]');
  writeFileSync(plan.classes, '{"files":{},"classes":[]}');
  writeFileSync(
    path.join(path.dirname(plan.structure), STRUCTURE_ENGINE_LOG),
    `not measured: ${reason}\n`,
  );
  writeEngineNotice(path.dirname(plan.structure), noticeFor(STRUCTURE_STEP, reason, failed));
  return true;
}

function clearedOutputs(plan: StructureEnginePlan): string {
  const directory = path.dirname(plan.structure);
  const logFile = path.join(directory, STRUCTURE_ENGINE_LOG);
  removeReports(plan);
  rmSync(logFile, { force: true });
  clearEngineNotice(directory, STRUCTURE_STEP.step);
  return logFile;
}

function argumentsOf(plan: StructureEnginePlan): string[] {
  return [
    'java-structure',
    '--structure',
    plan.structure,
    '--classes',
    plan.classes,
    '--project',
    plan.projectDir,
    ...plan.roots,
  ];
}

/**
 * The engine's part of the structure metrics as steps (see `runSteps`): ends true once the engine wrote
 * structure.json and classes.json (empty, with a notice, when the engine is off or fails), false, with no report
 * left behind, when the engine declines the module (exit status 3 with the reason on stderr), so the caller runs
 * StructureMetrics instead.
 */
export function* structureSteps(
  plan: StructureEnginePlan,
  environment: EngineEnvironment,
  log?: EngineLog,
): EngineSteps<boolean> {
  const logFile = clearedOutputs(plan);
  if (plan.roots.length === 0) {
    return false;
  }
  const binary = findEngine(environment);
  if (binary === undefined) {
    return notChecked(plan, NO_ENGINE_REASON, false);
  }
  const { status, stderr } = yield {
    argumentList: argumentsOf(plan),
    binary,
    environment,
  };
  const why = stderr.trim() === '' ? `exit status ${String(status)}` : stderr.trim();
  if (status === LEFT_TO_JVM) {
    return leftToJvm(plan, why, log);
  }
  if (status !== 0 || !existsSync(plan.structure) || !existsSync(plan.classes)) {
    return notChecked(plan, `the engine failed: ${why}`, true);
  }
  writeFileSync(logFile, ENGINE_USED);
  return true;
}

/** `structureSteps` run on their own. */
export function structureOnEngine(
  plan: StructureEnginePlan,
  environment: EngineEnvironment,
  { run, log }: EngineHooks = {},
): boolean {
  return runSteps(structureSteps(plan, environment, log), run);
}
