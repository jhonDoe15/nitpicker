import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { planText, type RulesPlan } from '../engine-families/plan-file.mts';
import { enginePlanOf, type PmdEnginePlan } from './engine/pmd-engine.mts';
import { writeGuardRulesets } from './rules-plan.mts';

export const PMD_RULESETS_LIST = 'pmd-rulesets.txt';
export const PMD_RUN_RULESETS_LIST = 'pmd-run-rulesets.txt';

/** Writes the guard rulesets of a PMD plan and the list of them; returns the plan of the engine's pass, if any. */
export function writePmdGuards(plan: RulesPlan): {
  readonly reportDir: string;
  readonly engine: PmdEnginePlan | undefined;
} {
  const reportDir = planText(plan, 'reportDir');
  const guards = writeGuardRulesets(plan);
  writeFileSync(path.join(reportDir, PMD_RULESETS_LIST), guards.join(','));
  return { reportDir, engine: enginePlanOf(plan['engine'], reportDir, guards) };
}

/** Writes the rulesets PMD still runs after the engine's pass, as the PMD task reads them. */
export function writeRunRulesets(reportDir: string, rulesets: readonly string[]): void {
  writeFileSync(path.join(reportDir, PMD_RUN_RULESETS_LIST), rulesets.join(','));
}
