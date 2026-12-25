import {
  COMPILE_FAILED_SKIPPED_RULE,
  RULE_CRASHED_RULE,
  TESTS_FAILED_RULES,
} from '../../../../shared/rules/finding-parts.mts';
import type { AnalyzerReport, Finding, ReportEntry } from '../../../../shared/values/findings.mts';

const testsFailedRules: readonly unknown[] = TESTS_FAILED_RULES;

export function isComparable(
  name: string,
  {
    stopped,
    baseReport,
    headReport,
    unknownFailures,
    toolErrors,
  }: {
    readonly stopped: boolean;
    readonly baseReport: AnalyzerReport | undefined;
    readonly headReport: AnalyzerReport | undefined;
    readonly unknownFailures: readonly Finding[] | undefined;
    readonly toolErrors: readonly ReportEntry[];
  },
): boolean {
  const hasBaseSide = stopped || baseReport !== undefined || unknownFailures !== undefined;
  return (
    hasBaseSide &&
    headReport !== undefined &&
    !toolErrors.some((error) => blocksComparison(error, name, stopped))
  );
}

function blocksComparison(error: ReportEntry, name: string, stopped: boolean): boolean {
  if (error.tool !== name || error.rule === RULE_CRASHED_RULE) {
    return false;
  }
  if (!stopped) {
    return true;
  }
  const baseTestsFailed = error.snapshot === 'base' && testsFailedRules.includes(error.rule);
  return error.rule !== COMPILE_FAILED_SKIPPED_RULE && !baseTestsFailed;
}
