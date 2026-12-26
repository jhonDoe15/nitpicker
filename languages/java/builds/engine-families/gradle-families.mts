import { writeFileSync } from 'node:fs';
import {
  engineLaunch,
  type EngineEnvironment,
  type EngineLog,
} from '../../../../shared/engine/engine-run.mts';
import { moduleLaunch } from '../../../../shared/engine/module/module-launch.mts';
import {
  failedSteps,
  runStepsTogether,
  type EngineSteps,
} from '../../../../shared/engine/module/engine-steps.mts';
import { fieldOf, listOf, messageOf, textOf } from '../../../../shared/values/readers.mts';
import { checkstyleEnginePlanOf, checkstyleSteps } from '../checkstyle/checkstyle-engine.mts';
import { cpdPlanOf, cpdSteps } from '../cpd/cpd-engine.mts';
import {
  planText,
  readPlan,
  writeCheckstyleGuards,
  type RulesPlan,
} from '../rulesets/plan-file.mts';
import { structureEnginePlanOf, structureSteps } from '../structure/structure-engine.mts';
import { errorProneBuilt, pmdBuilt, type BuiltFamily } from './rule-families.mts';

type Family = {
  readonly name: string;
  readonly kind: string;
  readonly plan: string;
  readonly guards: string | undefined;
};

function* checkstyleFamily(
  family: Family,
  environment: EngineEnvironment,
  log: EngineLog | undefined,
): EngineSteps<unknown> {
  if (family.guards !== undefined) {
    writeCheckstyleGuards(readPlan(family.guards));
  }
  return yield* checkstyleSteps(checkstyleEnginePlanOf(readPlan(family.plan)), environment, log);
}

function* alone(steps: EngineSteps<unknown>): EngineSteps<unknown> {
  return yield* steps;
}

function hooksOf(log: EngineLog | undefined): { readonly log?: EngineLog } {
  return log === undefined ? {} : { log };
}

function builtOf(
  family: Family,
  environment: EngineEnvironment,
  log: EngineLog | undefined,
): BuiltFamily {
  switch (family.kind) {
    case 'structure':
      return {
        steps: [
          alone(structureSteps(structureEnginePlanOf(readPlan(family.plan)), environment, log)),
        ],
      };
    case 'cpd':
      return { steps: [alone(cpdSteps(cpdPlanOf(readPlan(family.plan)), environment, log))] };
    case 'checkstyle':
      return { steps: [checkstyleFamily(family, environment, log)] };
    case 'errorprone':
      return errorProneBuilt(readPlan(family.plan), environment, hooksOf(log));
    case 'pmd':
      return pmdBuilt(readPlan(family.plan), environment, hooksOf(log));
    default:
      throw new Error(`unknown engine family: ${family.kind}`);
  }
}

function familySteps(
  family: Family,
  environment: EngineEnvironment,
  log: EngineLog | undefined,
): BuiltFamily {
  try {
    return builtOf(family, environment, log);
  } catch (error) {
    return { steps: [failedSteps(error)] };
  }
}

function finished(built: BuiltFamily, log: EngineLog | undefined): boolean {
  try {
    built.finish?.();
    return true;
  } catch (error) {
    log?.write(
      `nitpicker: a family's engine reports could not be written, its task runs alone: ${messageOf(error)}\n`,
    );
    return false;
  }
}

function familyOf(value: unknown): Family {
  const guards = fieldOf(value, 'guards');
  return {
    name: textOf(fieldOf(value, 'name')),
    kind: textOf(fieldOf(value, 'kind')),
    plan: textOf(fieldOf(value, 'plan')),
    guards: guards === undefined ? undefined : textOf(guards),
  };
}

type GradleFamiliesOptions = {
  readonly log?: EngineLog | undefined;
};

/**
 * The engine work of a Gradle project's structure, CPD and Checkstyle tasks, with their engine calls sent to one
 * `java-module` process per round (see `runStepsTogether`). The outcome file names the families that ended
 * without an error: their tasks read what the engine left on disk, as after their own call; the others make
 * their own call.
 */
export function runGradleFamilies(
  plan: RulesPlan,
  environment: EngineEnvironment,
  { log }: GradleFamiliesOptions = {},
): void {
  const families = listOf(plan['families']).map(familyOf);
  const built = families.map((family) => ({
    name: family.name,
    ...familySteps(family, environment, log),
  }));
  const owners = built.flatMap(({ steps }, at) => steps.map(() => at));
  const outcomes = runStepsTogether(
    built.flatMap(({ steps }) => steps),
    { launch: moduleLaunch(engineLaunch({}, 'detached'), { log }) },
  );
  const answered = built
    .filter(
      (family, at) =>
        outcomes.every((outcome, step) => owners[step] !== at || outcome.ok) &&
        finished(family, log),
    )
    .map(({ name }) => name);
  writeFileSync(planText(plan, 'outcome'), `${JSON.stringify({ answered })}\n`);
}
