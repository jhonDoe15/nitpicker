import { RULE_IDS } from '../../../policy.mts';
import type { Finding } from '../../../values/findings.mts';
import { identityCounter, reuseFinding } from '../../reuse/reuse-finding.mts';
import { crashesOf, type ConditionAnswer } from '../condition-rows.mts';

/** The findings of `shorter-condition` in what the engine answered. */
export function shorterConditionReports(answer: ConditionAnswer, analyzerName: string): Finding[] {
  const byUnit = Map.groupBy(answer.shorter, ({ unit }) => unit);
  const findings = [...byUnit].flatMap(([unit, found]) => {
    const numbered = identityCounter();
    return found.map(({ condition, form, reason, line }) =>
      reuseFinding(analyzerName, {
        key: 'shorterCondition',
        path: unit.file,
        identity: numbered(`shorter-condition:${unit.file}#${unit.name}:${condition}`),
        symbol: unit.name,
        line,
        values: { condition, form, reason },
      }),
    );
  });
  return [...findings, ...crashesOf(answer, RULE_IDS.shorterCondition, analyzerName)];
}
