import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { engineLaunch } from '../../../../../shared/engine/engine-run.mts';
import { moduleLaunch } from '../../../../../shared/engine/module/module-launch.mts';
import {
  failedSteps,
  runStepsTogether,
  type EngineSteps,
  type TogetherOptions,
} from '../../../../../shared/engine/module/engine-steps.mts';
import { attempt } from '../../../../../shared/values/attempt/attempt.mts';
import type { JavaEnvironment, JavaSpawn } from '../../../adapters/typed/java-values.mts';
import { cpdTask } from '../../guards/maven-pmd.mts';
import { checkstyleTask } from '../../lint/maven-checkstyle.mts';
import { architectureTask } from '../module-tasks.mts';
import { errorProneFamilies } from '../../errorprone/errorprone-families.mts';
import { pmdFamilies } from '../../pmd/maven-pmd-families.mts';
import { structureTask } from '../module-metrics.mts';

export type EngineFamiliesOptions = {
  readonly spawn?: JavaSpawn | undefined;
  readonly structure: Parameters<typeof structureTask>[0];
  readonly checkstyle: Parameters<typeof checkstyleTask>[0];
  readonly checks: Parameters<typeof cpdTask>[0] & Parameters<typeof architectureTask>[0];
  readonly errorProne: Parameters<typeof errorProneFamilies>[0];
  readonly pmd: Parameters<typeof pmdFamilies>[0];
};

/** Whether a module's engine families run as one task: only when the engine is there to answer them. */
export function engineFamiliesOn(environment: JavaEnvironment): boolean {
  return findEngine(environment) !== undefined;
}

type Families = {
  readonly families: readonly EngineSteps<unknown>[];
  readonly finish: () => void;
};

function safely(make: () => Families): Families {
  try {
    return make();
  } catch (error) {
    return { families: [failedSteps(error)], finish: () => undefined };
  }
}

function familiesOf(options: EngineFamiliesOptions): Families {
  const own = options.spawn === undefined ? {} : { spawn: options.spawn };
  const checks = { ...options.checks, ...own };
  const errorProne = safely(() => errorProneFamilies({ ...options.errorProne, ...own }));
  const pmd = safely(() => ({
    families: pmdFamilies({ ...options.pmd, ...own }),
    finish: () => undefined,
  }));
  return {
    families: [
      structureTask({ ...options.structure, ...own }),
      cpdTask(checks),
      checkstyleTask({ ...options.checkstyle, ...own }),
      architectureTask(checks),
      ...errorProne.families,
      ...pmd.families,
    ],
    finish: errorProne.finish,
  };
}

/**
 * The structure metrics, CPD, the Checkstyle reports (main, then test), the Spring architecture rules, Error Prone
 * (one family per source set), the custom rules and PMD of one module, with their engine calls sent to one
 * `java-module` process per round (see `runStepsTogether`); each family then runs its own tool for what the engine
 * left, as its task would alone. The first family that failed fails the task, once every family has run.
 */
export function runEngineFamilies(
  options: EngineFamiliesOptions,
  together: TogetherOptions = { launch: moduleLaunch(engineLaunch({}, 'detached')) },
): void {
  const { families, finish } = familiesOf(options);
  const outcomes = [...runStepsTogether(families, together), attempt(finish)];
  const failed = outcomes.find((outcome) => !outcome.ok);
  if (failed !== undefined) {
    throw failed.error;
  }
}
