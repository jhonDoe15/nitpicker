import type TypeScript from 'typescript';
import { isFieldRecord } from '../typed/engine.mts';
import { readLayout } from '../../../preset/head-policy.mts';
import { type Report, reportOf } from './report-nodes.mts';
import {
  assertsByExpectedError,
  isDescribeWithOptions,
  isInspectedMethod,
  isRequireInModuleFactory,
} from './test-calls.mts';

export type ReportFilter = {
  readonly rules: (ruleId: string) => boolean;
  readonly isFalsePositive: (report: Report, isTestFile: () => boolean) => boolean;
};

const RUNNER_NAMESPACES = ['vitest', 'jest', 'node-test', 'mocha'];

function runnerRule(name: string): (ruleId: string) => boolean {
  return (ruleId) => RUNNER_NAMESPACES.some((namespace) => ruleId === `${namespace}/${name}`);
}

function ruleIs(...ruleIds: readonly string[]): (ruleId: string) => boolean {
  return (ruleId) => ruleIds.includes(ruleId);
}

const FILTERS: readonly ReportFilter[] = [
  {
    rules: ruleIs('@typescript-eslint/unbound-method'),
    isFalsePositive: (report, isTestFile) => isTestFile() && isInspectedMethod(report.node),
  },
  {
    rules: ruleIs('@typescript-eslint/no-require-imports'),
    isFalsePositive: (report) => isRequireInModuleFactory(report.node),
  },
  {
    rules: runnerRule('expect-expect'),
    isFalsePositive: assertsByExpectedError,
  },
  {
    rules: ruleIs('node-test/valid-describe-callback'),
    isFalsePositive: (report) =>
      report.text.startsWith('Second argument must be function') && isDescribeWithOptions(report),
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
