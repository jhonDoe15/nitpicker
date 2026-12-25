import { DESIGN_RULE_IDS } from '../../../../project-rules/design/design-rules.mts';
import type { Facts } from '../../../facts/typed/fact-types.mts';
import { fieldOf, listOf, numberOr, textOf } from '../../../../values/readers.mts';
import type { Finding } from '../../../../values/findings.mts';
import { memberAnchor } from '../member-anchor.mts';
import type { DesignFinding } from '../../typed/design-types.mts';

const RULE = DESIGN_RULE_IDS.unreadResultField;
const FAILURES = new Set(['error', 'errors', 'failure', 'failed', 'isError']);

function unreadMessage(name: string, field: string, calls: number): string {
  const callers =
    calls === 1
      ? 'its only caller does not read it'
      : `none of its ${String(calls)} callers reads it`;
  const advice = FAILURES.has(field)
    ? `Show or handle \`${field}\` where the result is used, or remove what no caller reads.`
    : 'Remove what no caller reads, with the code that only fills it.';
  return `\`${name}\` returns \`${field}\`, but ${callers}. ${advice}`;
}

export function unreadResultFieldFindings(facts: Facts, finding: DesignFinding): Finding[] {
  return listOf(facts['unread']).flatMap((row) => {
    const file = textOf(fieldOf(row, 'file'));
    const name = textOf(fieldOf(row, 'name'));
    const calls = numberOr(fieldOf(row, 'calls'), 0);
    return listOf(fieldOf(row, 'fields')).flatMap((listed) => {
      const field = textOf(listed);
      return finding({
        rule: RULE,
        path: file,
        identity: `${RULE}:${file}:${name}.${field}`,
        symbol: `${name}.${field}`,
        line: numberOr(fieldOf(row, 'line'), 1),
        anchor: memberAnchor({ file, name, member: field }),
        message: unreadMessage(name, field, calls),
      });
    });
  });
}
