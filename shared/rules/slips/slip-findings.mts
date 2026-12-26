import { RULE_IDS } from '../../policy.mts';
import { present } from '../../near-duplicates/tree/nodes.mts';
import type { TreeNode } from '../../near-duplicates/tree/tree-types.mts';
import type { Finding } from '../../values/findings.mts';
import { resultRangeSlips } from './result-range.mts';
import { slipReports } from './slip-reports.mts';
import { functionUnitRule } from '../reuse/reuse-finding.mts';

type SlipUnit = {
  readonly file: string;
  readonly name: string;
  readonly tree?: TreeNode | undefined;
};

function unitFindings(unit: SlipUnit, analyzerName: string): Finding[] {
  return slipReports(unit, resultRangeSlips(present(unit.tree), unit.file), {
    analyzerName,
    key: 'resultSlip',
    prefix: 'result-slip',
  });
}

export const resultSlipFindings = functionUnitRule(RULE_IDS.resultSlip, unitFindings);
