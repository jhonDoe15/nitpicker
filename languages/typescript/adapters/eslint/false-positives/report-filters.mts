import type TypeScript from 'typescript';
import { isFieldRecord } from '../typed/engine.mts';
import { readLayout } from '../../../preset/head-policy.mts';
import { type Report, type ReportedFile, reportOf } from './report-nodes.mts';
import { isExpectInAliasedTest } from './test-blocks.mts';
import { isTemplateLanguageText } from './strings.mts';
import { isRandomOutsideSecrets } from './random-values.mts';
import { isDescribedTypeTestDirective } from './type-tests.mts';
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
  {
    rules: runnerRule('no-standalone-expect'),
    isFalsePositive: isExpectInAliasedTest,
  },
  {
    rules: ruleIs('no-template-curly-in-string'),
    isFalsePositive: isTemplateLanguageText,
  },
  {
    rules: ruleIs('no-restricted-properties'),
    isFalsePositive: (report) =>
      report.text.includes('Math.random() is predictable') && isRandomOutsideSecrets(report),
  },
  {
    rules: ruleIs('@typescript-eslint/ban-ts-comment'),
    isFalsePositive: (report, isTestFile) =>
      report.text.includes('ts-expect-error') && isDescribedTypeTestDirective(report, isTestFile),
  },
];

export function withoutKnownFalsePositives(
  messages: readonly unknown[],
  sourceFile: TypeScript.SourceFile,
  file: ReportedFile,
): unknown[] {
  let testFile: boolean | undefined;
  const isTestFile = (): boolean => (testFile ??= readLayout().isTestFile(file.relativePath));
  return messages.filter((message) => {
    if (!isFieldRecord(message) || typeof message.ruleId !== 'string') {
      return true;
    }
    const filters = FILTERS.filter((filter) => filter.rules(String(message.ruleId)));
    if (filters.length === 0) {
      return true;
    }
    const report = reportOf(message, sourceFile, file);
    return (
      report === undefined || !filters.some((filter) => filter.isFalsePositive(report, isTestFile))
    );
  });
}
