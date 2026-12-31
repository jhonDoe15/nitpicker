import { decidedConditionFindings } from '../../../../../shared/rules/conditions/test-support/condition-findings.mts';
import { ruleLines } from './rule-lines.mts';

export const decided = ruleLines(decidedConditionFindings, 'facts');
