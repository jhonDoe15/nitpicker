import { existsSync, rmSync } from 'node:fs';
import { fieldOf, textsOf } from '../../../../shared/values/readers.mts';
import { findEngine } from '../../../../shared/engine/engine-binary.mts';
import { runSteps, type EngineSteps } from '../../../../shared/engine/module/engine-steps.mts';
import {
  type EngineEnvironment,
  type EngineHooks,
  type EngineRun,
} from '../../../../shared/engine/engine-run.mts';
import { NO_ENGINE_REASON } from '../../../../shared/engine/notices/engine-notices.mts';

export type ClassEdgesPlan = {
  readonly out: string;
  readonly directories: readonly string[];
  readonly timeoutMs?: number | undefined;
};

export function classEdgesPlanOf(plan: unknown): ClassEdgesPlan {
  return {
    out: String(fieldOf(plan, 'out')),
    directories: textsOf(fieldOf(plan, 'directories')),
  };
}

export function* classEdgesSteps(
  plan: ClassEdgesPlan,
  environment: EngineEnvironment,
  log?: EngineHooks['log'],
): EngineSteps<boolean> {
  rmSync(plan.out, { force: true });
  const binary = findEngine(environment);
  const leftToJdeps = (reason: string): false => {
    rmSync(plan.out, { force: true });
    log?.write(`nitpicker: the engine did not build the class graph, jdeps does: ${reason}\n`);
    return false;
  };
  if (binary === undefined) {
    return leftToJdeps(NO_ENGINE_REASON);
  }
  const { status, stderr }: EngineRun = yield {
    argumentList: ['java-class-edges', '--out', plan.out, ...plan.directories],
    binary,
    environment,
    timeoutMs: plan.timeoutMs,
  };
  if (status !== 0 || !existsSync(plan.out)) {
    return leftToJdeps(stderr.trim() === '' ? `exit status ${String(status)}` : stderr.trim());
  }
  return true;
}

export function classEdgesOnEngine(
  plan: ClassEdgesPlan,
  environment: EngineEnvironment,
  { run, log }: EngineHooks = {},
): boolean {
  return runSteps(classEdgesSteps(plan, environment, log), run);
}
