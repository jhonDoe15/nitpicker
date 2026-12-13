import type TypeScript from 'typescript';
import { isFieldRecord } from '../typed/engine.mts';
import { readLayout } from '../../../preset/head-policy.mts';
import { type Report, reportOf } from './report-nodes.mts';
import { isInspectedMethod } from './test-calls.mts';

export type ReportFilter = {
  readonly rules: (ruleId: string) => boolean;
  readonly isFalsePositive: (report: Report, isTestFile: () => boolean) => boolean;
};

function ruleIs(...ruleIds: readonly string[]): (ruleId: string) => boolean {
  return (ruleId) => ruleIds.includes(ruleId);
}

const FILTERS: readonly ReportFilter[] = [
  {
    rules: ruleIs('@typescript-eslint/unbound-method'),
    isFalsePositive: (report, isTestFile) => isTestFile() && isInspectedMethod(report.node),
  },
];

export function withoutKnownFalsePositives(
  messages: readonly unknown[],
  sourceFile: TypeScript.SourceFile,
  relativePath: string,
): unknown[] {
  let testFile: boolean | undefined;
  const isTestFile = (): boolean => (testFile ??= readLayout().isTestFile(relativePath));
  return messages.filter((message) => {
    if (!isFieldRecord(message) || typeof message.ruleId !== 'string') {
      return true;
    }
    const filters = FILTERS.filter((filter) => filter.rules(String(message.ruleId)));
    if (filters.length === 0) {
      return true;
    }
    const report = reportOf(message, sourceFile, relativePath);
    return (
      report === undefined || !filters.some((filter) => filter.isFalsePositive(report, isTestFile))
    );
  });
}
