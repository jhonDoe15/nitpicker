import { DESIGN_RULE_IDS } from '../../../project-rules/design/design-rules.mts';
import type { Facts } from '../../facts/typed/fact-types.mts';
import { fieldOf, listOf, numberOr, textOf } from '../../../values/readers.mts';
import type { Finding } from '../../../values/findings.mts';
import { memberAnchor } from './member-anchor.mts';
import type { DesignFinding } from '../typed/design-types.mts';

const RULE = DESIGN_RULE_IDS.needlessParameter;

function needlessMessage(row: unknown): string {
  const calls = String(numberOr(fieldOf(row, 'calls'), 0));
  const value = fieldOf(row, 'value');
  const subject = `\`${textOf(fieldOf(row, 'name'))}\` takes \`${textOf(fieldOf(row, 'parameter'))}\``;
  return typeof value === 'string'
    ? `${subject}, but all ${calls} calls pass \`${value}\`. Remove the parameter and fold the value into the ` +
        'body, which drops the branches no caller reaches.'
    : `${subject}, but none of its ${calls} calls pass it. Remove the parameter and keep what the body does ` +
        'without it.';
}

export function needlessParameterFindings(facts: Facts, finding: DesignFinding): Finding[] {
  return listOf(facts['needless']).flatMap((row) => {
    const file = textOf(fieldOf(row, 'file'));
    const value = textOf(fieldOf(row, 'value') ?? '');
    const name = textOf(fieldOf(row, 'name'));
    const parameter = textOf(fieldOf(row, 'parameter'));
    const symbol = `${name}.${parameter}`;
    return finding({
      rule: RULE,
      path: file,
      identity: `${RULE}:${file}:${symbol}`,
      symbol,
      line: numberOr(fieldOf(row, 'line'), 1),
      anchor: memberAnchor({ file, name, member: parameter, value }),
      message: needlessMessage(row),
    });
  });
}
