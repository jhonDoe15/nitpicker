import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { engineLaunch } from '../../../../../shared/engine/engine-run.mts';
import { moduleLaunch } from '../../../../../shared/engine/module/module-launch.mts';
import {
  runStepsTogether,
  type EngineSteps,
  type TogetherOptions,
} from '../../../../../shared/engine/module/engine-steps.mts';
import { fieldOf, listOf, textOf } from '../../../../../shared/values/readers.mts';
import { callUntyped } from '../../../adapters/typed/java-values.mts';
import { environmentOf } from '../../../builds/cpd/cpd-engine.mts';
import { errorProneFamilies } from './errorprone-families.mts';
import { cpdTask } from '../../guards/maven-pmd.mts';
import { checkstyleTask } from '../../lint/maven-checkstyle.mts';
import { architectureTask } from '../module-tasks.mts';
import { structureTask } from '../module-metrics.mts';

type FamilyOptions = Readonly<Record<string, unknown>>;

export type EngineFamiliesOptions = {
  readonly spawn?: unknown;
  readonly structure: FamilyOptions;
  readonly checkstyle: FamilyOptions;
  readonly checks: FamilyOptions;
  readonly errorProne?: FamilyOptions | undefined;
};

export const ENGINE_FAMILIES = 'engineFamilies';

/** Whether a module's engine families run as one task: only when the engine is there to answer them. */
export function engineFamiliesOn(environment: unknown): boolean {
  return findEngine(environmentOf(environment)) !== undefined;
}

function familiesOf(options: EngineFamiliesOptions): EngineSteps<unknown>[] {
  const spawn = fieldOf(options, 'spawn');
  const own = spawn === undefined ? {} : { spawn };
  const structure = { ...options.structure, ...own };
  const checkstyle = { ...options.checkstyle, ...own };
  const checks = { ...options.checks, ...own };
  const reportDir = textOf(fieldOf(checks, 'reportDir'));
  const errorProne: readonly unknown[] =
    options.errorProne === undefined
      ? []
      : listOf(callUntyped(errorProneFamilies, { ...options.errorProne, ...own }));
  return [
    structureTask({ ...structure, reportDir }),
    cpdTask({ ...checks, reportDir }),
    ...[callUntyped(checkstyleTask, checkstyle)].filter(isSteps),
    architectureTask({ ...checks, module: fieldOf(checks, 'coverageModule') }),
    ...errorProne.filter(isSteps),
  ];
}

function isSteps(value: unknown): value is EngineSteps<unknown> {
  return typeof value === 'object' && value !== null && 'next' in value && 'throw' in value;
}

/**
 * The structure metrics, CPD, the Checkstyle reports (main, then test), the Spring architecture rules and Error Prone
 * (one family per source set, see `errorProneFamilies`) of one module, with their engine calls sent to one
 * `java-module` process per round (see `runStepsTogether`); each family then runs its own tool for what the engine
 * left, as its task would alone. Error Prone comes last, so its compile does not hold up the others' remainders.
 * The first family that failed fails the task, once every family has run.
 */
export function runEngineFamilies(
  options: EngineFamiliesOptions,
  together: TogetherOptions = { launch: moduleLaunch(engineLaunch({}, 'detached')) },
): void {
  const failure = runStepsTogether(familiesOf(options), together).find(({ ok }) => !ok);
  if (failure !== undefined && !failure.ok) {
    throw failure.error;
  }
}
