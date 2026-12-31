import type { Finding } from '../../../values/findings.mts';
import { identityCounter, reuseFinding } from '../../reuse/reuse-finding.mts';
import { crashesOf, type ConditionAnswer, type FoundSlip } from '../condition-rows.mts';

const KEYS: Readonly<Record<FoundSlip['rule'], string>> = {
  'integer-slip': 'integerSlip',
  'result-slip': 'resultSlip',
};

/** The findings of `integer-slip` or `result-slip` in what the engine answered. */
export function slipReports(
  answer: ConditionAnswer,
  rule: FoundSlip['rule'],
  analyzerName: string,
): Finding[] {
  const ofRule = answer.slips.filter((slip) => slip.rule === rule);
  const byUnit = Map.groupBy(ofRule, ({ unit }) => unit);
  const findings = [...byUnit].flatMap(([unit, slips]) => {
    const numbered = identityCounter();
    return slips.map(({ text, line, subject, fix }) =>
      reuseFinding(analyzerName, {
        key: KEYS[rule],
        path: unit.file,
        identity: numbered(`${rule}:${unit.file}#${unit.name}:${text ?? String(line)}`),
        symbol: unit.name,
        line,
        values: { subject, fix },
      }),
    );
  });
  return [...findings, ...crashesOf(answer, rule, analyzerName)];
}
