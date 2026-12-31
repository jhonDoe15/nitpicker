import {
  answerOf,
  CONDITION_RULES,
  noteConditionFailure,
  type ConditionRow,
} from '../../../../../shared/rules/conditions/condition-rows.mts';
import { CONDITION_REPORTS } from '../../../../../shared/rules/conditions/findings/condition-reports.mts';
import {
  answeredReport,
  type ReportLine,
} from '../../../../../shared/rules/near-duplicates/report/engine-report.mts';
import { RULE_IDS } from '../../../../../shared/policy.mts';
import type { Finding } from '../../../../../shared/values/findings.mts';

export type FunctionName = {
  readonly function: number;
  readonly file: string;
  readonly name: string;
};
export type FunctionRows = {
  readonly nearDuplicates: readonly ReportLine[];
  readonly names: readonly FunctionName[];
  readonly conditions: readonly ConditionRow[];
};
/** What the engine says about the functions as a whole: how many it read, and why a check could not run. */
export type FunctionCheck = {
  readonly functions: number;
  readonly nearDuplicateFailures: readonly string[];
  readonly conditionFailures: readonly string[];
};

/** The rules over what the functions of Java and Kotlin do. */
export const JVM_FUNCTION_RULES: readonly string[] = [RULE_IDS.nearDuplicate, ...CONDITION_RULES];

function nearDuplicateFindings(
  lines: readonly ReportLine[],
  { functions, nearDuplicateFailures }: FunctionCheck,
  analyzerName: string,
): Finding[] {
  const isAsked = functions > 0 && nearDuplicateFailures.length === 0;
  return isAsked ? answeredReport(lines, analyzerName) : [];
}

/** The findings about functions in what the engine answered, with a notice when the condition rules failed. */
export function functionFindings(
  { nearDuplicates, names, conditions }: FunctionRows,
  check: FunctionCheck,
  analyzerName: string,
): Finding[] {
  const byNumber = new Map(names.map((name) => [name.function, name]));
  const answer = answerOf(conditions, (at) => byNumber.get(at));
  for (const reason of check.conditionFailures) {
    noteConditionFailure(reason);
  }
  return [
    ...nearDuplicateFindings(nearDuplicates, check, analyzerName),
    ...Object.values(CONDITION_REPORTS).flatMap((report) => report(answer, analyzerName)),
  ];
}
