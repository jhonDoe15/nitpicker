import type { Finding } from '../../../values/findings.mts';
import type { DecidedUnit, RuleContext } from '../typed/decided-types.mts';
import { conditionAnswer, type ConditionAnswer } from '../condition-rows.mts';
import { duplicateBranchReports } from '../findings/duplicate-branches.mts';
import { decidedConditionReports } from '../findings/decided-conditions.mts';
import { shorterConditionReports } from '../findings/shorter-conditions.mts';
import { slipReports } from '../findings/slips.mts';

type Reports = (answer: ConditionAnswer, analyzerName: string) => Finding[];
type Findings = (units: readonly DecidedUnit[], context: RuleContext) => Finding[];

function findingsOf(rule: string, reports: Reports): Findings {
  return (units, { analyzerName, isExcepted }) =>
    reports(conditionAnswer(units, { rules: [rule], isExcepted }), analyzerName);
}

/** The findings of one rule alone in the units. */
export const decidedConditionFindings = findingsOf('decided-condition', decidedConditionReports);
export const duplicateBranchFindings = findingsOf('duplicate-branch', duplicateBranchReports);
export const shorterConditionFindings = findingsOf('shorter-condition', shorterConditionReports);
export const integerSlipFindings = findingsOf('integer-slip', (answer, analyzerName) =>
  slipReports(answer, 'integer-slip', analyzerName),
);
export const resultSlipFindings = findingsOf('result-slip', (answer, analyzerName) =>
  slipReports(answer, 'result-slip', analyzerName),
);
