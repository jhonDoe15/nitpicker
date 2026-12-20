import { writeFileSync } from 'node:fs';
import path from 'node:path';
import type { EngineEnvironment, EngineLog } from '../../../../shared/engine/engine-run.mts';
import type { EngineSteps } from '../../../../shared/engine/module/engine-steps.mts';
import { customRulesSteps } from '../custom-rules/custom-rules-engine.mts';
import { errorPronePlanOf } from '../errorprone/errorprone-engine.mts';
import { errorProneFamilies } from '../errorprone/steps/error-prone-steps.mts';
import { pmdSteps } from '../rulesets/engine/pmd-engine.mts';
import { PMD_RUN_RULESETS_LIST, writePmdGuards } from '../rulesets/pmd-guards.mts';
import type { RulesPlan } from './plan-file.mts';

/** The engine steps of one family of a Gradle project, and what to run once every family has run. */
export type BuiltFamily = {
  readonly steps: EngineSteps<unknown>[];
  readonly finish?: () => void;
};

/** The Error Prone engine step of every source set of a project, one family each. */
export function errorProneBuilt(
  plan: RulesPlan,
  environment: EngineEnvironment,
  log: EngineLog | undefined,
): BuiltFamily {
  const { families, finish } = errorProneFamilies(
    errorPronePlanOf(plan),
    environment,
    log === undefined ? {} : { log },
  );
  return { steps: families, finish };
}

function* writtenPmd(steps: EngineSteps<string[]>, reportDir: string): EngineSteps<void> {
  const rulesets = yield* steps;
  writeFileSync(path.join(reportDir, PMD_RUN_RULESETS_LIST), rulesets.join(','));
}

/**
 * The PMD task's engine work: its guard rulesets are written first, then the project's Java custom rules and the
 * engine's PMD pass are two families whose calls go to the same process, and the rulesets PMD still runs are
 * written where the PMD task reads them.
 */
export function pmdBuilt(
  plan: RulesPlan,
  environment: EngineEnvironment,
  log: EngineLog | undefined,
): BuiltFamily {
  const { reportDir, engine } = writePmdGuards(plan);
  return engine === undefined
    ? { steps: [] }
    : {
        steps: [
          customRulesSteps(engine, environment),
          writtenPmd(pmdSteps(engine, environment, log === undefined ? {} : { log }), reportDir),
        ],
      };
}
