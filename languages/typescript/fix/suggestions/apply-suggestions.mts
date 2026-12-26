import { keepsBehaviour } from './suggestion-checks.mts';
import type { LintMessage } from './typed/suggestion-views.mts';
import { isRuleSelected, pickedSuggestions, suggestionName } from './suggestion-rules.mts';

const BYTE_ORDER_MARK = '﻿';

export type SuggestionEdit = {
  readonly start: number;
  readonly end: number;
  readonly text: string;
  readonly rule: string | undefined;
  readonly line: number | undefined;
};

type AppliedSuggestion = { readonly rule: string; readonly line: number | undefined };

function isPosition(value: unknown): value is number {
  return Number.isInteger(value);
}

export function textEditOf(
  fix: LintMessage['fix'],
): Pick<SuggestionEdit, 'start' | 'end' | 'text'> | undefined {
  const [start, end] = fix?.range ?? [];
  const text = fix?.text;
  return isPosition(start) && isPosition(end) && start <= end && typeof text === 'string'
    ? { start, end, text }
    : undefined;
}

function onlySuggestion({ ruleId, suggestions }: LintMessage) {
  const picked = ruleId === undefined ? undefined : pickedSuggestions[ruleId];
  const offered = (suggestions ?? []).filter(
    ({ messageId }) => picked === undefined || messageId === picked,
  );
  return offered.length === 1 ? offered[0] : undefined;
}

export function singleSuggestionEdit(
  message: LintMessage,
  source: string,
): SuggestionEdit | undefined {
  const { ruleId, fatal, fix } = message;
  if (fatal === true || fix !== undefined) {
    return undefined;
  }
  const edit = textEditOf(onlySuggestion(message)?.fix);
  return edit !== undefined && edit.end <= source.length && keepsBehaviour(ruleId, source, edit)
    ? { ...edit, rule: ruleId, line: message.line }
    : undefined;
}

function nonOverlapping(edits: readonly SuggestionEdit[]): SuggestionEdit[] {
  const kept: SuggestionEdit[] = [];
  for (const edit of edits.toSorted((left, right) => left.start - right.start)) {
    const previous = kept.at(-1);
    if (previous === undefined || edit.start >= previous.end) {
      kept.push(edit);
    }
  }
  return kept;
}

export function applySuggestions({
  text,
  messages,
  selectedRules = [],
}: {
  readonly text: string;
  readonly messages: readonly LintMessage[];
  readonly selectedRules?: readonly string[];
}): { readonly text: string; readonly applied: readonly AppliedSuggestion[] } {
  const marked = text.startsWith(BYTE_ORDER_MARK);
  const body = marked ? text.slice(BYTE_ORDER_MARK.length) : text;
  const edits = nonOverlapping(
    messages
      .filter(({ ruleId }) => isRuleSelected(ruleId, selectedRules))
      .map((message) => singleSuggestionEdit(message, body))
      .filter((edit): edit is SuggestionEdit => edit !== undefined),
  );
  let result = body;
  for (const edit of edits.toReversed()) {
    result = `${result.slice(0, edit.start)}${edit.text}${result.slice(edit.end)}`;
  }
  return {
    text: marked ? `${BYTE_ORDER_MARK}${result}` : result,
    applied: edits.map(({ rule, line }) => ({ rule: suggestionName(rule), line })),
  };
}
