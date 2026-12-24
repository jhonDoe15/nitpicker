import type { Rule } from 'eslint';
import { withReportFilter } from '../../rule-hints.mts';

type Fix = Rule.ReportDescriptor['fix'];
type Edit = Rule.Fix;
type Data = Rule.ReportDescriptor['data'];
type Suggestion = Rule.SuggestionReportDescriptor;

const LONE_SURROGATE = /\p{Surrogate}/gu;
const HEXADECIMAL = 16;
const TWO_UNIT_CHARACTER = /^[^\0-\uFFFF]$/u;

function escaped(text: string): string {
  return text.replaceAll(
    LONE_SURROGATE,
    (half) => String.raw`\u` + half.charCodeAt(0).toString(HEXADECIMAL),
  );
}

function escapedData(data: Data): { readonly data?: NonNullable<Data> } {
  if (data === undefined) {
    return {};
  }
  const entries = Object.entries(data).map(
    ([name, value]) => [name, typeof value === 'string' ? escaped(value) : value] as const,
  );
  return { data: Object.fromEntries(entries) };
}

function splitsCharacter(source: string, offset: number): boolean {
  return TWO_UNIT_CHARACTER.test(source.slice(offset - 1, offset + 1));
}

function readsBack(source: string, { range, text }: Edit): boolean {
  return text.isWellFormed() && !range.some((offset) => splitsCharacter(source, offset));
}

function joined(source: string, edits: readonly Edit[]): Edit {
  return edits
    .toSorted((left, right) => left.range[0] - right.range[0])
    .reduce((left, right) => ({
      range: [left.range[0], right.range[1]],
      text: left.text + source.slice(left.range[1], right.range[0]) + right.text,
    }));
}

function widened(source: string, { range: [start, end], text }: Edit): Edit {
  const from = splitsCharacter(source, start) ? start - 1 : start;
  const to = splitsCharacter(source, end) ? end + 1 : end;
  return { range: [from, to], text: source.slice(from, start) + text + source.slice(end, to) };
}

function wholeEdits(source: string, edits: readonly Edit[]): readonly Edit[] {
  if (edits.every((edit) => readsBack(source, edit))) {
    return edits;
  }
  const edit = widened(source, joined(source, edits));
  return edit.text.isWellFormed() ? [edit] : [];
}

function editsOf(result: ReturnType<NonNullable<Fix>> | undefined): Edit[] {
  if (result === undefined || result === null) {
    return [];
  }
  return Symbol.iterator in result ? [...result] : [result];
}

function wholeFix(fix: Fix, source: string): NonNullable<Fix> {
  return (fixer) => wholeEdits(source, editsOf(fix?.(fixer)));
}

function wholeSuggestion(suggestion: Suggestion, source: string): Suggestion {
  return {
    ...suggestion,
    ...escapedData(suggestion.data),
    fix: wholeFix(suggestion.fix, source),
  };
}

function wholeReport(report: Rule.ReportDescriptor, source: string): Rule.ReportDescriptor {
  return {
    ...report,
    ...('message' in report ? { message: escaped(report.message) } : {}),
    ...escapedData(report.data),
    ...(typeof report.fix === 'function' ? { fix: wholeFix(report.fix, source) } : {}),
    ...(report.suggest
      ? { suggest: report.suggest.map((suggestion) => wholeSuggestion(suggestion, source)) }
      : {}),
  };
}

/**
 * A rule whose reports never hold half of a character outside the basic plane, which oxlint's plugin host cannot
 * read back: such a half is written as an escape in messages, and a fix that touches one rewrites the whole character.
 */
export function withWholeCharacters(rule: Rule.RuleModule): Rule.RuleModule {
  return withReportFilter(
    rule,
    (context) => (report) => wholeReport(report, context.sourceCode.text),
  );
}
