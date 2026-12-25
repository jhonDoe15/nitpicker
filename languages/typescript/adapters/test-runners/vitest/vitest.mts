import path from 'node:path';
import { timeoutSetupSource } from './test-timeouts-setup.mts';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { runNodeTool } from '../../quality-areas/typed/tooling.mts';
import { projectTestRetry, readHeadPolicyFile } from '../typed/runner-tools.mts';
import type { TestFileResult, TestOptions, TestRun } from '../typed/runner-types.mts';
import { fieldOf, listOf } from '../../../../../shared/values/readers.mts';
import { readRun, removeTemporary, temporaryProjectPath, testTimeouts } from '../test-run.mts';
import { checkoutModulePath } from '../../../../../shared/paths/checkout-module.mts';
import { vitestRetryArguments } from '../../../preset/project-configs/test-runner/test-retry.mts';
import { RUNNER_NAMES } from '../../../preset/test-runner/runners.mts';
import { consoleProducerPath, startTestConsole } from '../test-console-run.mts';
import { FAILURE_DETAILS_VARIABLE } from '../../../preset/test-failures/vitest-failure-details.config.mts';
import { MOCK_PIN_ENVIRONMENT_VARIABLE } from './mock-pin-variable.mts';
import { KEEP_PROJECT_TYPESCRIPT } from '../../../typescript-api/api-redirect.mts';

import { jsonFile } from '../../../../../shared/values/json/json-file.mts';

const REPORTER_OPTION = '--reporter';

const TIMEOUT_SETUP_VARIABLE = 'NITPICKER_TEST_TIMEOUT_SETUP';
const TIMEOUT_LIMITS_VARIABLE = 'NITPICKER_TEST_TIMEOUT_LIMITS';

const QUALITY_CONFIG = 'languages/typescript/preset/defaults/vitest.quality.config.ts';
const FAILURE_DETAILS_REPORTER =
  'languages/typescript/preset/test-failures/vitest-failure-details.config.mjs';

type RecordedDetail = {
  readonly file?: unknown;
  readonly name?: unknown;
  readonly expected?: unknown;
  readonly actual?: unknown;
};

function takeDetail(
  details: RecordedDetail[],
  file: string | undefined,
  name: string | undefined,
): RecordedDetail | undefined {
  const index = details.findIndex((detail) => detail.file === file && detail.name === name);
  return index === -1 ? undefined : details.splice(index, 1)[0];
}

function addFailureDetails(testResult: TestFileResult, details: RecordedDetail[]): void {
  for (const assertion of testResult.assertionResults ?? []) {
    const detail =
      assertion.status === 'failed'
        ? takeDetail(details, testResult.name, assertion.fullName)
        : undefined;
    if (detail?.expected !== undefined) {
      assertion.failureDetails = [
        { expected: detail.expected, actual: detail.actual, formatted: true },
      ];
    }
  }
}

function withFailureDetails(run: TestRun, detailsPath: string): TestRun {
  if (!(run.failed && existsSync(detailsPath))) {
    return run;
  }
  const details: RecordedDetail[] = listOf(jsonFile(detailsPath)).map((detail) => ({
    file: fieldOf(detail, 'file'),
    name: fieldOf(detail, 'name'),
    expected: fieldOf(detail, 'expected'),
    actual: fieldOf(detail, 'actual'),
  }));
  for (const testResult of run.report.testResults ?? []) {
    addFailureDetails(testResult, details);
  }
  return run;
}

function reportArguments(options: TestOptions, reportPath: string): string[] {
  return [
    REPORTER_OPTION,
    'json',
    '--outputFile',
    reportPath,
    REPORTER_OPTION,
    checkoutModulePath(path.join(options.policyRoot, FAILURE_DETAILS_REPORTER)),
  ];
}

function timeoutEnvironment(
  setupPath: string,
  policy: Parameters<typeof testTimeouts>[1],
): Readonly<Record<string, string>> {
  return {
    [TIMEOUT_SETUP_VARIABLE]: setupPath,
    [TIMEOUT_LIMITS_VARIABLE]: JSON.stringify(testTimeouts(undefined, policy)),
  };
}

function modeArguments(options: TestOptions): string[] {
  if (options.rerun === undefined) {
    return ['--coverage'];
  }
  const { namePattern } = options.rerun;
  return [
    '--maxWorkers=1',
    ...(namePattern === undefined ? [] : ['--testNamePattern', namePattern]),
  ];
}

type VitestPaths = {
  readonly configPath: string;
  readonly setupPath: string;
  readonly reportPath: string;
  readonly detailsPath: string;
};

type TimeoutPlan = {
  readonly policy: Parameters<typeof testTimeouts>[1];
  readonly configured: boolean;
};

export function vitestArguments(
  options: TestOptions,
  { configPath, reportPath }: Pick<VitestPaths, 'configPath' | 'reportPath'>,
  {
    policy,
    configured,
    consoleProducer,
  }: TimeoutPlan & { readonly consoleProducer: string | undefined },
): string[] {
  return [
    'run',
    '--config',
    configPath,
    ...modeArguments(options),
    ...(configured ? [] : ['--testTimeout', String(testTimeouts(undefined, policy).testTimeoutMs)]),
    ...vitestRetryArguments(projectTestRetry('vitest', options.environment)),
    ...reportArguments(options, reportPath),
    ...(options.rerun?.files ?? []),
    ...(consoleProducer === undefined ? [] : [REPORTER_OPTION, consoleProducer]),
  ];
}

export function vitestEnvironment(
  options: TestOptions,
  { setupPath, detailsPath }: Pick<VitestPaths, 'setupPath' | 'detailsPath'>,
  { policy, configured }: TimeoutPlan,
): Readonly<Record<string, string>> {
  return {
    [KEEP_PROJECT_TYPESCRIPT]: '1',
    [FAILURE_DETAILS_VARIABLE]: detailsPath,
    [MOCK_PIN_ENVIRONMENT_VARIABLE]: options.rerun?.withoutMockPin === true ? '1' : '0',
    ...(configured ? timeoutEnvironment(setupPath, policy) : {}),
  };
}

export function runVitest(options: TestOptions): TestRun {
  const policy = readHeadPolicyFile(options.environment);
  const configured = policy.tools?.tests?.timeouts !== undefined;
  const configPath = temporaryProjectPath(options, 'vitest.config.ts');
  const setupPath = temporaryProjectPath(options, 'test-timeouts.mjs');
  const reportPath = temporaryProjectPath(options, 'vitest-report.json');
  const detailsPath = temporaryProjectPath(options, 'vitest-failure-details.json');
  writeFileSync(setupPath, timeoutSetupSource(options.policyRoot));
  writeFileSync(configPath, readFileSync(path.join(options.policyRoot, QUALITY_CONFIG), 'utf8'));
  const testConsole = startTestConsole(options, { collectsLines: false });
  try {
    const result = runNodeTool({
      options,
      relativeToolPath: 'vitest/vitest.mjs',
      arguments_: vitestArguments(
        options,
        { configPath, reportPath },
        {
          policy,
          configured,
          consoleProducer: testConsole.enabled ? consoleProducerPath(options, 'vitest') : undefined,
        },
      ),
      environment: {
        ...testConsole.environment,
        ...vitestEnvironment(options, { setupPath, detailsPath }, { policy, configured }),
      },
      acceptedStatuses: [0, 1],
    });
    return withFailureDetails(
      readRun({
        reportPath,
        result,
        runnerName: RUNNER_NAMES.vitest,
        snapshot: options.snapshot,
      }),
      detailsPath,
    );
  } finally {
    removeTemporary(reportPath, detailsPath, configPath, setupPath);
  }
}
