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
  type StepsOutcome,
} from '../../../../shared/engine/module/engine-steps.mts';
import { fieldOf, listOf, textOf } from '../../../../shared/values/readers.mts';
import { checkstyleEnginePlanOf, checkstyleSteps } from '../checkstyle/checkstyle-engine.mts';
import { cpdPlanOf, cpdSteps } from '../cpd/cpd-engine.mts';
import { gatheredSets } from '../errorprone/engine-sets.mts';
import {
  errorPronePlanOf,
  errorProneSetSteps,
  writeSetOutcomes,
} from '../errorprone/errorprone-engine.mts';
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

function errorProneFamily(
  family: Family,
  environment: EngineEnvironment,
  log: EngineLog | undefined,
): EngineSteps<unknown>[] {
  const plan = errorPronePlanOf(readPlan(family.plan));
  const sets = errorProneSetSteps(plan, environment, log);
  return gatheredSets(sets ?? [], (outcomes) => {
    if (sets !== undefined) {
      writeSetOutcomes(plan, outcomes, log);
    }
  });
}

type Planned =
  | { readonly kind: 'steps'; readonly steps: EngineSteps<unknown>[] }
  | { readonly kind: 'own-call' };

function plannedOf(
  family: Family,
  environment: EngineEnvironment,
  log: EngineLog | undefined,
): Planned {
  if (family.kind !== 'errorprone') {
    return { kind: 'steps', steps: [familySteps(family, environment, log)] };
  }
  try {
    return { kind: 'steps', steps: errorProneFamily(family, environment, log) };
  } catch {
    return { kind: 'own-call' };
  }
}

function stepsIn(planned: Planned): EngineSteps<unknown>[] {
  return planned.kind === 'steps' ? planned.steps : [];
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

function endedWell(
  planned: readonly Planned[],
  outcomes: readonly StepsOutcome[],
): boolean[] {
  const counts = planned.map((entry) => stepsIn(entry).length);
  return planned.map((entry, at) => {
    const start = counts.slice(0, at).reduce((sum, count) => sum + count, 0);
    return (
      entry.kind === 'steps' &&
      outcomes.slice(start, start + entry.steps.length).every((outcome) => outcome.ok)
    );
  });
}

type GradleFamiliesOptions = {
  readonly log?: EngineLog | undefined;
};

/**
 * The engine work of a Gradle project's structure, CPD, Checkstyle and Error Prone engine tasks, with their engine
 * calls sent to one `java-module` process per round (see `runStepsTogether`); Error Prone is one family per source
 * set, and the set that ends last writes the project's Error Prone engine reports (see `gatheredSets`). The outcome
 * file names the families that ended without an error: their tasks read what the engine left on disk, as after
 * their own call; the others make their own call.
 */
export function runGradleFamilies(
  plan: RulesPlan,
  environment: EngineEnvironment,
  { log }: GradleFamiliesOptions = {},
): void {
  const families = listOf(plan['families']).map(familyOf);
  const planned = families.map((family) => plannedOf(family, environment, log));
  const launch = moduleLaunch(engineLaunch({}, 'detached'), { log });
  const outcomes = runStepsTogether(planned.flatMap(stepsIn), { launch });
  const ended = endedWell(planned, outcomes);
  const answered = families.filter((_, at) => ended[at] === true).map(({ name }) => name);
  writeFileSync(planText(plan, 'outcome'), `${JSON.stringify({ answered })}\n`);
}
