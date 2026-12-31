import type { ReportEntry } from '../../shared/values/findings.mts';

function sortKey(value: unknown): string {
  return typeof value === 'string' ? value : '';
}

export function sortFindings(entries: readonly ReportEntry[]): ReportEntry[] {
  return entries.toSorted(
    (left, right) =>
      sortKey(left.tool).localeCompare(sortKey(right.tool)) ||
      sortKey(left.path).localeCompare(sortKey(right.path)) ||
      sortKey(left.rule).localeCompare(sortKey(right.rule)) ||
      sortKey(left['identity']).localeCompare(sortKey(right['identity'])),
  );
}
