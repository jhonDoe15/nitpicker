import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { engineLaunch } from '../../../../../shared/engine/engine-run.mts';
import { moduleLaunch } from '../../../../../shared/engine/module/module-launch.mts';
import {
  runStepsTogether,
  type EngineSteps,
  type TogetherOptions,
} from '../../../../../shared/engine/module/engine-steps.mts';
import { fieldOf, textOf } from '../../../../../shared/values/readers.mts';
import { callUntyped } from '../../../adapters/typed/java-values.mts';
import { environmentOf } from '../../../builds/cpd/cpd-engine.mts';
import { cpdTask } from '../../guards/maven-pmd.mts';
import { checkstyleTask } from '../../lint/maven-checkstyle.mts';
import { architectureTask } from '../module-tasks.mts';
import { errorProneFamilies } from '../../errorprone/errorprone-families.mts';
import { pmdFamilies } from '../../pmd/maven-pmd-families.mts';
import { structureTask } from '../module-metrics.mts';

type FamilyOptions = Readonly<Record<string, unknown>>;

export type EngineFamiliesOptions = {
  readonly spawn?: unknown;
  readonly structure: FamilyOptions;
  readonly checkstyle: FamilyOptions;
  readonly checks: FamilyOptions;
  readonly errorProne: FamilyOptions;
  readonly pmd: FamilyOptions;
};

export const ENGINE_FAMILIES = 'engineFamilies';

/** Whether a module's engine families run as one task: only when the engine is there to answer them. */
export function engineFamiliesOn(environment: unknown): boolean {
  return findEngine(environmentOf(environment)) !== undefined;
}

type Families = {
  readonly steps: EngineSteps<unknown>[];
  readonly finishers: readonly (() => void)[];
};

function familiesOf(options: EngineFamiliesOptions): Families {
  const spawn = fieldOf(options, 'spawn');
  const own = spawn === undefined ? {} : { spawn };
  const structure = { ...options.structure, ...own };
  const checkstyle = { ...options.checkstyle, ...own };
  const checks = { ...options.checks, ...own };
  const reportDir = textOf(fieldOf(checks, 'reportDir'));
  const errorProne = safely(() =>
    callUntyped(errorProneFamilies, { ...options.errorProne, ...own }),
  );
  const pmd = safely(() => callUntyped(pmdFamilies, { ...options.pmd, ...own }));
  return {
    steps: [
      structureTask({ ...structure, reportDir }),
      cpdTask({ ...checks, reportDir }),
      ...[callUntyped(checkstyleTask, checkstyle)].filter(isSteps),
      architectureTask({ ...checks, module: fieldOf(checks, 'coverageModule') }),
      ...errorProne.families,
      ...pmd.families,
    ],
    finishers: [errorProne.finish],
  };
}

function* failed(error: unknown): EngineSteps<void> {
  yield* [];
  throw error;
}

function safely(make: () => unknown): { families: EngineSteps<unknown>[]; finish: () => void } {
  try {
    return familiesFrom(make());
  } catch (error) {
    return { families: [failed(error)], finish: () => undefined };
  }
}

function familiesFrom(value: unknown): { families: EngineSteps<unknown>[]; finish: () => void } {
  if (Array.isArray(value) && value.every(isSteps)) {
    return { families: value, finish: () => undefined };
  }
  const families = fieldOf(value, 'families');
  const finish = fieldOf(value, 'finish');
  if (Array.isArray(families) && families.every(isSteps) && typeof finish === 'function') {
    return { families, finish: () => void Reflect.apply(finish, undefined, []) };
  }
  throw new TypeError('The Error Prone and PMD families did not come back as engine steps');
}

function isSteps(value: unknown): value is EngineSteps<unknown> {
  return typeof value === 'object' && value !== null && 'next' in value && 'throw' in value;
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
  const { steps, finishers } = familiesOf(options);
  const outcomes = runStepsTogether(steps, together);
  const errors = [
    ...outcomes.flatMap((outcome) => (outcome.ok ? [] : [outcome.error])),
    ...finishers.flatMap((finish) => {
      try {
        finish();
        return [];
      } catch (error) {
        return [error];
      }
    }),
  ];
  if (errors.length > 0) {
    throw errors[0];
  }
}
