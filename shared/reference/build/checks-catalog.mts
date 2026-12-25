import { DUPLICATES_MODE, RULES } from '../../policy.mts';
import { presetTitle, type PresetId, PRESET_IDS } from '../../languages/presets.mts';
import { largest } from '../../lists/lists.mts';
import type { ColumnedRule } from '../../project-rules/typed/rule-types.mts';
import { required } from '../../values/required.mts';
import { textOf } from '../../values/readers.mts';

const ENFORCEMENT_TEXT: Readonly<Record<string, string>> = {
  true: 'enforced',
  false: 'not enforced',
  partial: 'partial',
  reported: 'report-only',
};
const REPORT_ONLY_TEXT: Readonly<Record<string, string>> = {
  true: 'report-only',
  false: 'not enforced',
  partial: 'partial, report-only',
};
const NOT_APPLICABLE = 'does not apply';

function cellText(rule: ColumnedRule, language: PresetId): string {
  if (rule.notApplicable?.[language] !== undefined) {
    return NOT_APPLICABLE;
  }
  const texts = rule.reportOnly === true ? REPORT_ONLY_TEXT : ENFORCEMENT_TEXT;
  const enforcement = String(rule.enforcedBy[language]);
  return required(texts[enforcement], `text for the enforcement ${enforcement}`);
}

function notApplicableNotes(): string {
  const notes = RULES.flatMap((rule) =>
    Object.entries(rule.notApplicable ?? {}).map(
      ([language, reason]) => `- \`${rule.id}\`, ${presetTitle(language)}: ${reason}`,
    ),
  );
  return `\nWhere a rule does not apply:\n\n${notes.join('\n')}\n`;
}

const GENERATED_BLOCK_START = '<!-- generated:custom-rules begin (npm run gen:checks) -->';
const GENERATED_BLOCK_END = '<!-- generated:custom-rules end -->';

function escapedPipes(text: string): string {
  return text.replaceAll('|', '\\|');
}

export function renderCustomRulesTable(): string {
  const header = [
    'Rule',
    'Check',
    'Default limit',
    ...PRESET_IDS.map((language) => presetTitle(language)),
  ];
  const body = RULES.map((rule): string[] => [
    `\`${rule.id}\``,
    `\`${rule.check}\``,
    escapedPipes(rule.limit),
    ...PRESET_IDS.map((language) => escapedPipes(cellText(rule, language))),
  ]);
  const widths = header.map((title, column) =>
    largest([title.length, ...body.map((row) => textOf(row[column]).length)]),
  );
  function line(cells: readonly string[]): string {
    return `| ${cells.map((cell, i) => cell.padEnd(Number(widths[i]))).join(' | ')} |`;
  }
  const separator = `| ${widths.map((width) => '-'.repeat(width)).join(' | ')} |`;
  return `${[line(header), separator, ...body.map(line)].join('\n')}\n${notApplicableNotes()}`;
}

export function applyGeneratedBlock(text: string): string {
  const start = text.indexOf(GENERATED_BLOCK_START);
  const end = text.indexOf(GENERATED_BLOCK_END);
  if (start === -1 || end === -1 || end < start) {
    throw new Error(
      `spec/checks.md must contain the markers ${GENERATED_BLOCK_START} and ${GENERATED_BLOCK_END}`,
    );
  }
  return `${text.slice(0, start + GENERATED_BLOCK_START.length)}\n\n${renderCustomRulesTable()}\n${text.slice(end)}`;
}

export function applyJscpdMode(text: string): string {
  return text.replace(/("mode":\s*)"[^"]*"/, `$1${JSON.stringify(DUPLICATES_MODE)}`);
}
