import { isQueryBuilderCallback } from './query-builders/query-builder.mts';
import { isAmbientNamespace } from './ambient/ambient.mts';
import type TypeScript from 'typescript';
import { isFieldRecord } from '../typed/engine.mts';
import { readLayout } from '../../../preset/head-policy.mts';
import { type Report, type ReportedFile, reportOf } from './report-nodes.mts';
import { isExpectInAliasedTest } from './runner-calls/test-blocks.mts';
import { isTemplateLanguageText } from './values/strings.mts';
import { isRandomOutsideSecrets } from './values/random-values.mts';
import { isDescribedTypeTestDirective } from './runner-calls/type-tests.mts';
import {
  isInsideDeprecatedDeclaration,
  repairedDeprecationMessage,
} from './values/deprecations.mts';
import {
  assertsByExpectedError,
  isDescribeWithOptions,
  isInspectedMethod,
  isRequireInModuleFactory,
} from './runner-calls/test-calls.mts';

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
    rules: ruleIs('@typescript-eslint/no-misused-promises'),
    isFalsePositive: isQueryBuilderCallback,
  },
  {
    rules: ruleIs('@typescript-eslint/no-namespace'),
    isFalsePositive: isAmbientNamespace,
  },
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
      report.text.includes('ts-expect-error') &&
      !report.text.includes('must match') &&
      isDescribedTypeTestDirective(report, isTestFile),
  },
  {
    rules: ruleIs('@typescript-eslint/no-deprecated'),
    isFalsePositive: isInsideDeprecatedDeclaration,
  },
];

const DEPRECATED = '@typescript-eslint/no-deprecated';

function locatedReport(
  message: Record<string, unknown>,
  sourceFile: TypeScript.SourceFile,
  file: ReportedFile,
): Report | undefined {
  try {
    return reportOf(message, sourceFile, file);
  } catch {
    return undefined;
  }
}

function repaired(message: unknown, report: Report | undefined): unknown {
  const text = report?.ruleId === DEPRECATED ? repairedDeprecationMessage(report) : undefined;
  return text === undefined || !isFieldRecord(message) ? message : { ...message, message: text };
}

export function withoutKnownFalsePositives(
  messages: readonly unknown[],
  sourceFile: TypeScript.SourceFile,
  file: ReportedFile,
): unknown[] {
  let testFile: boolean | undefined;
  const isTestFile = (): boolean => (testFile ??= readLayout().isTestFile(file.relativePath));
  return messages.flatMap((message) => {
    if (!isFieldRecord(message) || typeof message.ruleId !== 'string') {
      return [message];
    }
    const ruleId = message.ruleId;
    const filters = FILTERS.filter((filter) => filter.rules(ruleId));
    if (filters.length === 0 && ruleId !== DEPRECATED) {
      return [message];
    }
    const report = locatedReport(message, sourceFile, file);
    const dropped =
      report !== undefined && filters.some((filter) => filter.isFalsePositive(report, isTestFile));
    return dropped ? [] : [repaired(message, report)];
  });
}
