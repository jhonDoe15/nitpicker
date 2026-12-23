import { DESIGN_RULE_IDS } from '../../../project-rules/design/design-rules.mts';
import type { Facts } from '../../facts/typed/fact-types.mts';
import { fieldOf, listOf, numberOr, textOf } from '../../../values/readers.mts';
import type { Finding } from '../../../values/findings.mts';
import type { DesignFinding } from '../typed/design-types.mts';

const RULE = DESIGN_RULE_IDS.unusedResult;

function unusedMessage(row: unknown): string {
  const calls = numberOr(fieldOf(row, 'calls'), 0);
  const failure = fieldOf(row, 'failure');
  const callers = calls === 1 ? 'its only call drops it' : `all ${String(calls)} calls drop it`;
  const advice =
    typeof failure === 'string'
      ? `The value has an \`${failure}\` member, so a failure may be dropped unseen: handle it at the call, ` +
        'or stop returning it.'
      : 'Stop building the value, or make a caller use it.';
  return `\`${textOf(fieldOf(row, 'name'))}\` returns a value and ${callers}. ${advice}`;
}

export function unusedResultFindings(facts: Facts, finding: DesignFinding): Finding[] {
  return listOf(facts['unused']).flatMap((row) => {
    const file = textOf(fieldOf(row, 'file'));
    const name = textOf(fieldOf(row, 'name'));
    return finding({
      rule: RULE,
      path: file,
      identity: `${RULE}:${file}:${name}`,
      symbol: name,
      line: numberOr(fieldOf(row, 'line'), 1),
      message: unusedMessage(row),
    });
  });
}
