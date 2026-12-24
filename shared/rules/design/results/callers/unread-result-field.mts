import { DESIGN_RULE_IDS } from '../../../../project-rules/design/design-rules.mts';
import type { Facts } from '../../../facts/typed/fact-types.mts';
import { quoted } from '../../design-finding.mts';
import { fieldOf, listOf, numberOr, textOf } from '../../../../values/readers.mts';
import type { Finding } from '../../../../values/findings.mts';
import type { DesignFinding } from '../../typed/design-types.mts';

const RULE = DESIGN_RULE_IDS.unreadResultField;
const FAILURES = new Set(['error', 'errors', 'failure', 'failed', 'isError']);

function unreadMessage(row: unknown, fields: readonly string[]): string {
  const name = textOf(fieldOf(row, 'name'));
  const calls = numberOr(fieldOf(row, 'calls'), 0);
  const callers = calls === 1 ? 'its only caller' : `none of its ${String(calls)} callers`;
  const reads = `${calls === 1 ? 'does not read' : 'reads'} ${fields.length === 1 ? 'it' : 'them'}`;
  const failure = fields.find((field) => FAILURES.has(field));
  const advice =
    failure === undefined
      ? 'Remove what no caller reads, with the code that only fills it.'
      : `Show or handle \`${failure}\` where the result is used, or remove what no caller reads.`;
  return `\`${name}\` returns ${quoted(fields)}, but ${callers} ${reads}. ${advice}`;
}

export function unreadResultFieldFindings(facts: Facts, finding: DesignFinding): Finding[] {
  return listOf(facts['unread']).flatMap((row) => {
    const file = textOf(fieldOf(row, 'file'));
    const symbol = textOf(fieldOf(row, 'name'));
    const fields = listOf(fieldOf(row, 'fields')).map((field) => textOf(field));
    const key = `fields:${fields.join(',')}`;
    return finding({
      rule: RULE,
      path: file,
      identity: `${RULE}:${file}:${symbol}`,
      symbol,
      line: numberOr(fieldOf(row, 'line'), 1),
      anchor: { key, moveKey: `${symbol}:${key}` },
      message: unreadMessage(row, fields),
    });
  });
}
