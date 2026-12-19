import { writeFileSync } from 'node:fs';
import {
  engineLaunch,
  type EngineEnvironment,
  type EngineLog,
} from '../../../../shared/engine/engine-run.mts';
import { moduleLaunch } from '../../../../shared/engine/module/module-launch.mts';
import {
  runStepsTogether,
  type EngineSteps,
  type TogetherOptions,
} from '../../../../shared/engine/module/engine-steps.mts';
import { fieldOf, listOf, textOf } from '../../../../shared/values/readers.mts';
import { checkstyleEnginePlanOf, checkstyleSteps } from '../checkstyle/checkstyle-engine.mts';
import { cpdPlanOf, cpdSteps } from '../cpd/cpd-engine.mts';
import { planText, readPlan, writeCheckstyleGuards, type RulesPlan } from './plan-file.mts';
import { structureEnginePlanOf, structureSteps } from '../structure/structure-engine.mts';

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

function* familySteps(
  family: Family,
  environment: EngineEnvironment,
  log: EngineLog | undefined,
): EngineSteps<unknown> {
  switch (family.kind) {
    case 'structure':
      return yield* structureSteps(structureEnginePlanOf(readPlan(family.plan)), environment, log);
    case 'cpd':
      return yield* cpdSteps(cpdPlanOf(readPlan(family.plan)), environment, log);
    case 'checkstyle':
      return yield* checkstyleFamily(family, environment, log);
    default:
      throw new Error(`unknown engine family: ${family.kind}`);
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
  readonly together?: TogetherOptions | undefined;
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
  {
    log,
    together = { launch: moduleLaunch(engineLaunch({}, 'detached'), { log }) },
  }: GradleFamiliesOptions = {},
): void {
  const families = listOf(plan['families']).map(familyOf);
  const outcomes = runStepsTogether(
    families.map((family) => familySteps(family, environment, log)),
    together,
  );
  const answered = families.filter((_, at) => outcomes[at]?.ok === true).map(({ name }) => name);
  writeFileSync(planText(plan, 'outcome'), `${JSON.stringify({ answered })}\n`);
}
