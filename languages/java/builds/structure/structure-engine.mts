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

export type StructureEnginePlan = {
  readonly structure: string;
  readonly classes: string;
  readonly projectDir: string;
  readonly roots: readonly string[];
};

export const STRUCTURE_ENGINE_LOG = 'structure-engine-log.txt';
const ENGINE_USED = 'the engine wrote these reports\n';

export function structureEnginePlanOf(plan: unknown): StructureEnginePlan {
  return {
    structure: String(fieldOf(plan, 'structure')),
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

/**
 * The engine's part of the structure metrics as steps (see `runSteps`): ends true once the engine wrote
 * structure.json and classes.json, false, with no report left behind, when the engine is off or declines the
 * module (exit status 3 with the reason on stderr), so the caller runs StructureMetrics instead.
 */
export function* structureSteps(
  plan: StructureEnginePlan,
  environment: EngineEnvironment,
  log?: EngineLog,
): EngineSteps<boolean> {
  const logFile = path.join(path.dirname(plan.structure), STRUCTURE_ENGINE_LOG);
  removeReports(plan);
  rmSync(logFile, { force: true });
  const binary = findEngine(environment);
  if (binary === undefined || plan.roots.length === 0) {
    return false;
  }
  const { status, stderr } = yield {
    argumentList: [
      'java-structure',
      '--structure',
      plan.structure,
      '--classes',
      plan.classes,
      '--project',
      plan.projectDir,
      ...plan.roots,
    ],
    binary,
    environment,
  };
  if (status !== 0 || !existsSync(plan.structure) || !existsSync(plan.classes)) {
    return leftToJvm(plan, stderr.trim() || `exit status ${String(status)}`, log);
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
