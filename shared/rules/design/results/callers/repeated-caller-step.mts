import { DESIGN_RULE_IDS } from '../../../../project-rules/design/design-rules.mts';
import type { Facts } from '../../../facts/typed/fact-types.mts';
import { fieldOf, listOf, numberOr, textOf } from '../../../../values/readers.mts';
import type { Finding } from '../../../../values/findings.mts';
import type { DesignFinding } from '../../typed/design-types.mts';

const RULE = DESIGN_RULE_IDS.repeatedCallerStep;

function stepMessage(row: unknown): string {
  const step = fieldOf(row, 'step');
  const name = textOf(fieldOf(row, 'name'));
  const callers = `All ${String(numberOr(fieldOf(row, 'calls'), 0))} callers of \`${name}\``;
  if (textOf(fieldOf(step, 'kind')) === 'default') {
    const fallback = `${textOf(fieldOf(step, 'operator'))} ${textOf(fieldOf(step, 'value'))}`;
    return (
      `${callers} add the same fallback, \`${fallback}\`. Return that value from \`${name}\`, so that no ` +
      'caller has to know it.'
    );
  }
  const into = textOf(fieldOf(step, 'into'));
  return (
    `${callers} only pass its result to \`${into}\` (${textOf(fieldOf(step, 'file'))}). Do that step inside ` +
    `\`${name}\` and return the finished result, so that no caller can forget it.`
  );
}

export function repeatedCallerStepFindings(facts: Facts, finding: DesignFinding): Finding[] {
  return listOf(facts['steps']).flatMap((row) => {
    const file = textOf(fieldOf(row, 'file'));
    const symbol = textOf(fieldOf(row, 'name'));
    return finding({
      rule: RULE,
      path: file,
      identity: `${RULE}:${file}:${symbol}`,
      symbol,
      line: numberOr(fieldOf(row, 'line'), 1),
      message: stepMessage(row),
    });
  });
}
