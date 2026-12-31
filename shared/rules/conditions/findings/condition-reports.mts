import type { Finding } from '../../../values/findings.mts';
import type { ConditionAnswer } from '../condition-rows.mts';
import { decidedConditionReports } from './decided-conditions.mts';
import { duplicateBranchReports } from './duplicate-branches.mts';
import { shorterConditionReports } from './shorter-conditions.mts';
import { slipReports } from './slips.mts';

type Report = (answer: ConditionAnswer, analyzerName: string) => Finding[];

/** What each rule about conditions and branches reports of an answer of the engine. */
export const CONDITION_REPORTS = {
  'decided-condition': decidedConditionReports,
  'duplicate-branch': duplicateBranchReports,
  'result-slip': (answer, analyzerName) => slipReports(answer, 'result-slip', analyzerName),
  'integer-slip': (answer, analyzerName) => slipReports(answer, 'integer-slip', analyzerName),
  'shorter-condition': shorterConditionReports,
} satisfies Record<string, Report>;
