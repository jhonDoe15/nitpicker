import { engineLaunch, type EngineEnvironment } from '../../../../shared/engine/engine-run.mts';
import { moduleLaunch } from '../../../../shared/engine/module/module-launch.mts';
import { runStepsTogether } from '../../../../shared/engine/module/engine-steps.mts';
import { textsOf } from '../../../../shared/values/readers.mts';
import {
  pmdSteps,
  type PmdEngineHooks,
  type PmdEnginePlan,
} from '../rulesets/engine/pmd-engine.mts';
import { customRulesSteps, type CustomRulesPlan } from './custom-rules-engine.mts';

export type PmdAndCustomRulesPlans = {
  readonly pmd: PmdEnginePlan;
  readonly custom: CustomRulesPlan;
};

/**
 * The engine's PMD pass and the project's Java custom rules on one module: their two engine calls go to one
 * `java-module` process, which reads and parses each file once for both, and each writes the report it writes
 * alone. Returns the rulesets PMD still runs. The PMD pass is finished first when the custom rules fail, and the
 * custom rules' error is thrown after it.
 */
export function pmdAndCustomRulesOnEngine(
  { pmd, custom }: PmdAndCustomRulesPlans,
  environment: EngineEnvironment,
  hooks: PmdEngineHooks = {},
): string[] {
  const [customOutcome, pmdOutcome] = runStepsTogether(
    [customRulesSteps(custom, environment), pmdSteps(pmd, environment, hooks)],
    { launch: moduleLaunch(engineLaunch(hooks, 'detached'), { log: hooks.log }) },
  );
  for (const outcome of [customOutcome, pmdOutcome]) {
    if (outcome?.ok === false) {
      throw outcome.error;
    }
  }
  return textsOf(pmdOutcome?.ok === true ? pmdOutcome.value : []);
}
