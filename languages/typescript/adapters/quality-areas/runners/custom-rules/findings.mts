import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import type { EngineFinding } from '../../../../../../shared/engine/engine-rows.mts';
import type { Finding } from '../../../static-checks/shared.mts';
import type { RuleHeader } from './rule-list.mts';

export const CUSTOM_PREFIX = 'custom/';

/** The code a row reports, from its start to its end; engine columns count UTF-16 units, as JavaScript strings do. */
function reportedText(lines: readonly string[], row: EngineFinding): string {
  const end = row.end ?? { line: row.line, column: row.column };
  if (end.line === row.line) {
    return (lines[row.line - 1] ?? '').slice(row.column - 1, end.column - 1);
  }
  const first = (lines[row.line - 1] ?? '').slice(row.column - 1);
  const middle = lines.slice(row.line, end.line - 1);
  const last = (lines[end.line - 1] ?? '').slice(0, end.column - 1);
  return [first, ...middle, last].join('\n');
}

/** The finding's identity leaves its line out, so code moving inside the file keeps it: the reported code's hash. */
function identityOf(lines: readonly string[], row: EngineFinding): string {
  const code = reportedText(lines, row).split(/\s+/u).filter(Boolean).join(' ');
  return `code:${createHash('sha256').update(code).digest('hex').slice(0, 16)}`;
}

function byPosition(left: EngineFinding, right: EngineFinding): number {
  return (
    left.file.localeCompare(right.file) || left.line - right.line || left.column - right.column
  );
}

/** The engine's rows as findings of the analyzer: one per row of a known rule, `warning` rules report-only. */
export function customFindings(
  analyzerName: string,
  {
    root,
    rows,
    rules,
  }: { root: string; rows: readonly EngineFinding[]; rules: readonly RuleHeader[] },
): Finding[] {
  const byId = new Map(rules.map((rule) => [`${CUSTOM_PREFIX}${rule.id}`, rule]));
  const texts = new Map<string, readonly string[]>();
  const linesOf = (file: string): readonly string[] => {
    const known = texts.get(file);
    if (known !== undefined) {
      return known;
    }
    const lines = readFileSync(path.join(root, file), 'utf8').split('\n');
    texts.set(file, lines);
    return lines;
  };
  const seen = new Map<string, number>();
  const occurrence = (row: EngineFinding, identity: string): string => {
    const key = `${row.rule}\n${row.file}\n${identity}`;
    const count = seen.get(key) ?? 0;
    seen.set(key, count + 1);
    return count === 0 ? identity : `${identity}#${String(count)}`;
  };
  return [...rows].sort(byPosition).flatMap((row) => {
    const rule = byId.get(row.rule);
    if (rule === undefined) {
      return [];
    }
    const finding: Finding = {
      tool: analyzerName,
      rule: row.rule,
      path: row.file,
      identity: occurrence(row, identityOf(linesOf(row.file), row)),
      message: row.message,
      classification: rule.severity === 'warning' ? 'descriptive' : 'enforceable',
      location: {
        line: row.line,
        column: row.column,
        ...(row.end === undefined ? {} : { endLine: row.end.line }),
      },
    };
    return rule.labels.length === 0 ? [finding] : [{ ...finding, labels: [...rule.labels] }];
  });
}
