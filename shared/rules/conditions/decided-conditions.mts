import { RULE_IDS } from '../../policy.mts';
import type { Finding } from '../../values/findings.mts';
import { identityCounter, reuseFinding } from '../reuse/reuse-finding.mts';
import { foundConditions, type FoundCondition } from './condition-rows.mts';
import type { DecidedUnit, RuleContext } from '../decided/typed/decided-types.mts';

type Outcome = { readonly consequence: string; readonly fix: string };

const OUTCOMES: Readonly<Record<'true' | 'false' | 'value' | 'operand', Outcome>> = {
  true: { consequence: '', fix: 'Remove the check, or fix the condition that was meant.' },
  false: {
    consequence: ', so the code it guards never runs',
    fix: 'Remove it, or fix the condition that was meant.',
  },
  value: {
    consequence: '',
    fix: 'Write the constant (`true` or `false`), or fix the test that was meant.',
  },
  operand: { consequence: '', fix: 'Remove the operand, or fix the condition that was meant.' },
};

function outcomeOf({ part, verdict }: FoundCondition): Outcome {
  return OUTCOMES[part === 'condition' ? verdict : part];
}

export function decidedConditionFindings(
  units: readonly DecidedUnit[],
  context: RuleContext,
): Finding[] {
  const numbered = identityCounter();
  const { found, crashes } = foundConditions(units, {
    ...context,
    rule: RULE_IDS.decidedCondition,
  });
  const findings = found.map((condition) => {
    const { unit, verdict, reason, line } = condition;
    const base = `${unit.file}#${unit.name}:${verdict}:${condition.condition}`;
    return reuseFinding(context.analyzerName, {
      key: 'decidedCondition',
      path: unit.file,
      identity: numbered(`decided-condition:${base}`),
      symbol: unit.name,
      line,
      values: { condition: condition.condition, verdict, reason, ...outcomeOf(condition) },
    });
  });
  return [...findings, ...crashes];
}
