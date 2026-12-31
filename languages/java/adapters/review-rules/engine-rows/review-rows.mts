import { engineEnvironment } from '../../../../../shared/engine/engine-environment.config.mts';
import { engineStepLines } from '../../../../../shared/engine/engine-files.mts';
import { readEngineLinesSync } from '../../../../../shared/engine/engine-rows.mts';
import { isUnanswered } from '../../../../../shared/engine/notices/notice-scope.mts';
import {
  fieldOf,
  fieldsOf,
  numberOr,
  parseJson,
  textOf,
} from '../../../../../shared/values/readers.mts';
import {
  AFFIX_BOUNDARY_RULE,
  AFFIX_REPLACE_RULE,
  CASE_LOOKUP_RULE,
  PRECONDITION_MESSAGE_RULE,
  QUERY_TEXT_RULE,
  OBJECT_LISTING_RULE,
  BACKOFF_RULE,
  COPIED_CONSTANT_RULE,
  COPY_PASTED_TEST_RULE,
  EXPANDING_REPLACEMENT_RULE,
  FIXED_DELAY_RULE,
  INDEX_BOUND_RULE,
  MAX_VALUE_RULE,
  NAN_GUARD_RULE,
  NEGATIVE_COUNT_RULE,
  NULL_FALL_THROUGH_RULE,
  NULLABLE_RETURN_RULE,
  PATTERN_TRANSLATION_RULE,
  RESPONSE_BODY_RULE,
  SELF_RECURSION_RULE,
  UNESCAPED_HTML_RULE,
  WALL_CLOCK_RULE,
  ROUND_TRIP_RULE,
  SPRING_CONTEXT_RULE,
  MUTATING_METHOD_RULE,
  DELEGATE_SKIPS_DEFAULT_RULE,
  HIDDEN_INHERITED_FIELD_RULE,
} from '../../../catalog/rules/review-rule-names.mts';
import type { MainSourceOptions } from '../java-sources.mts';
import { listedFiles } from './listed-files.mts';

export type ReviewRow = {
  readonly rule: string;
  readonly file: string;
  readonly kotlin: boolean;
  readonly line: number;
  readonly data: Readonly<Record<string, unknown>>;
};

const COMMAND = 'java-review';
const STEP = {
  step: COMMAND,
  tool: 'pmd',
  label: 'PMD',
  unchecked: "nitpicker's Java and Kotlin source rules that run on the engine",
  advice: 'Install or fix the engine to check them.',
};
export const ENGINE_REVIEW_RULES = [
  COPIED_CONSTANT_RULE,
  COPY_PASTED_TEST_RULE,
  MAX_VALUE_RULE,
  RESPONSE_BODY_RULE,
  NAN_GUARD_RULE,
  NEGATIVE_COUNT_RULE,
  INDEX_BOUND_RULE,
  BACKOFF_RULE,
  WALL_CLOCK_RULE,
  NULL_FALL_THROUGH_RULE,
  NULLABLE_RETURN_RULE,
  FIXED_DELAY_RULE,
  SELF_RECURSION_RULE,
  PATTERN_TRANSLATION_RULE,
  EXPANDING_REPLACEMENT_RULE,
  UNESCAPED_HTML_RULE,
  AFFIX_BOUNDARY_RULE,
  AFFIX_REPLACE_RULE,
  CASE_LOOKUP_RULE,
  PRECONDITION_MESSAGE_RULE,
  QUERY_TEXT_RULE,
  OBJECT_LISTING_RULE,
  ROUND_TRIP_RULE,
  SPRING_CONTEXT_RULE,
  MUTATING_METHOD_RULE,
  DELEGATE_SKIPS_DEFAULT_RULE,
  HIDDEN_INHERITED_FIELD_RULE,
];

function rowOf(line: unknown): ReviewRow {
  const file = textOf(fieldOf(line, 'file'));
  return {
    rule: textOf(fieldOf(line, 'rule')),
    file,
    kotlin: file.endsWith('.kt'),
    line: numberOr(fieldOf(line, 'line'), 0),
    data: fieldsOf(fieldOf(line, 'data')),
  };
}

/** The rows `java-review` wrote to the file `out`. */
export function readReviewRows(out: string): readonly ReviewRow[] {
  return [...readEngineLinesSync(out, parseJson)]
    .filter((line) => fieldOf(line, 'rule') !== undefined)
    .map(rowOf);
}

export function reviewRows(
  projectRoot: string,
  options: MainSourceOptions,
  rules: readonly string[],
): readonly ReviewRow[] {
  const files = listedFiles(projectRoot, options, rules);
  if (files.length === 0) {
    return [];
  }
  const rows = engineStepLines(
    COMMAND,
    { lines: [{ checks: rules }, ...files], environment: engineEnvironment(), step: STEP },
    readReviewRows,
  );
  return isUnanswered(rows) || rows === undefined ? [] : rows;
}
