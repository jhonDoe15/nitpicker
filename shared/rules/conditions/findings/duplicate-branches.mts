import { RULE_IDS } from '../../../policy.mts';
import type { Finding } from '../../../values/findings.mts';
import { identityCounter, reuseFinding } from '../../reuse/reuse-finding.mts';
import { crashesOf, type ConditionAnswer } from '../condition-rows.mts';

/** The findings of `duplicate-branch` in what the engine answered. */
export function duplicateBranchReports(answer: ConditionAnswer, analyzerName: string): Finding[] {
  const byUnit = Map.groupBy(answer.branches, ({ unit }) => unit);
  const findings = [...byUnit].flatMap(([unit, branches]) => {
    const numbered = identityCounter();
    return branches.map(({ identity, line, subject, fix, repeat }): Finding => ({
      ...reuseFinding(analyzerName, {
        key: 'duplicateBranch',
        path: unit.file,
        identity: numbered(`duplicate-branch:${unit.file}#${unit.name}:${identity}`),
        symbol: unit.name,
        line,
        values: { subject, fix },
      }),
      classification: repeat ? 'enforceable' : 'descriptive',
    }));
  });
  return [...findings, ...crashesOf(answer, RULE_IDS.duplicateBranch, analyzerName)];
}
