import { sentences } from './places/advice.mts';
import { printable } from './text.mts';
import type { ReportEntry } from '../../../../shared/values/findings.mts';
import { fieldOf, textOf } from '../../../../shared/values/readers.mts';

const printed: (value: unknown) => string = printable;

const MUTANT_RULE_PREFIX = 'mutant-';
const MAX_CONSOLE_NOTES = 10;

function isDesignNote({ classification, metric, rule }: ReportEntry): boolean {
  return (
    classification === 'descriptive' &&
    metric === undefined &&
    !textOf(rule).startsWith(MUTANT_RULE_PREFIX)
  );
}

export function designNoteLines(
  findings: readonly ReportEntry[],
  diagnosticsPath: string,
  { snapshot }: { readonly snapshot: boolean },
): string[] {
  const notes = findings.filter(isDesignNote);
  if (notes.length === 0) {
    return [];
  }
  const noun = notes.length === 1 ? 'note' : 'notes';
  const scope = snapshot ? 'in the snapshot' : 'new';
  const lines = [
    `Design ${noun} for review (not failing): ${String(notes.length)} ${scope}`,
    ...notes.slice(0, MAX_CONSOLE_NOTES).map(designNoteLine),
  ];
  if (notes.length > MAX_CONSOLE_NOTES) {
    lines.push(`  … ${String(notes.length - MAX_CONSOLE_NOTES)} more; see ${diagnosticsPath}`);
  }
  return lines;
}

function designNoteLine(finding: ReportEntry): string {
  const location =
    finding['location'] === undefined ? '' : `:${String(fieldOf(finding['location'], 'line'))}`;
  const [sentence = ''] = sentences(printed(finding.message));
  return `  ${textOf(finding.tool)}/${textOf(finding.rule)} ${textOf(finding.path)}${location} ${sentence}`;
}
