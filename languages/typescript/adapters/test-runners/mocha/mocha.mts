import { textOf } from '../../../../../shared/values/readers.mts';
import { checkoutModulePath } from '../../../../../shared/paths/checkout-module.mts';
import { projectTestRetry, spawnNodeTool, withoutOptions } from '../typed/runner-tools.mts';
import { readTestReport as readTestReportJson } from '../../quality-areas/reporting/test-report.mts';
import type { NodeToolResult } from '../../static-checks/shared.mts';
import type { RunnerCommand, TestOptions, TestReport, TestRun } from '../typed/runner-types.mts';
import {
  MOCHA_OPTIONS_NITPICKER_SETS,
  RUNNER_NAMES,
} from '../../../preset/test-runner/runners.mts';
import { startV8Coverage } from '../v8-coverage/v8-coverage-run.mts';
import {
  finishedRun,
  removeTemporary,
  runnableTestFiles,
  temporaryProjectPath,
  testTimeoutMs,
  uncoveredRun,
} from '../test-run.mts';
import { loadFailureReport, mochaReportOf, reportFromMocha } from './mocha-report.mts';
import { existsSync } from 'node:fs';
import path from 'node:path';
import { consoleProducerPath, startTestConsole } from '../test-console-run.mts';

const REQUIRE_OPTION = '--require';

const sourcePath: (file: string) => string = checkoutModulePath;
export const RESTORE_SINON_PLUGIN = sourcePath(path.join(import.meta.dirname, 'restore-sinon.mjs'));
const UNIQUE_FILES = sourcePath(path.join(import.meta.dirname, 'mocha-files.config.mjs'));

function mochaReport({
  options,
  mochaReportPath,
  result,
  testFiles,
}: {
  readonly options: TestOptions;
  readonly mochaReportPath: string;
  readonly result: NodeToolResult;
  readonly testFiles: readonly string[];
}): TestReport {
  const loadFailure = existsSync(mochaReportPath)
    ? undefined
    : loadFailureReport(result.stderr, testFiles);
  if (loadFailure !== undefined) {
    return loadFailure;
  }
  return reportFromMocha(
    mochaReportOf(
      readTestReportJson(mochaReportPath, result, {
        runnerName: RUNNER_NAMES.mocha,
        snapshot: options.snapshot,
      }),
    ),
    options.projectRoot,
  );
}

export function mochaArguments(
  options: TestOptions,
  command: RunnerCommand,
  {
    testFiles,
    mochaReportPath,
    consoleEnabled,
    retries,
  }: {
    readonly testFiles: readonly string[];
    readonly mochaReportPath: string;
    readonly consoleEnabled: boolean;
    readonly retries: unknown;
  },
): string[] {
  return [
    ...withoutOptions(command.arguments_, MOCHA_OPTIONS_NITPICKER_SETS),
    REQUIRE_OPTION,
    RESTORE_SINON_PLUGIN,
    REQUIRE_OPTION,
    UNIQUE_FILES,
    ...(consoleEnabled ? [REQUIRE_OPTION, consoleProducerPath(options, 'mocha')] : []),
    '--reporter',
    'json',
    '--reporter-option',
    `output=${mochaReportPath}`,
    '--timeout',
    String(testTimeoutMs(options, testFiles)),
    '--retries',
    textOf(retries),
    '--no-bail',
    '--no-forbid-only',
    ...(options.rerun?.namePattern === undefined ? [] : ['--grep', options.rerun.namePattern]),
    ...testFiles,
  ];
}

export async function runMocha(options: TestOptions, command: RunnerCommand): Promise<TestRun> {
  const retries = projectTestRetry('mocha', options.environment) ?? 0;
  const testFiles = options.rerun?.files ?? runnableTestFiles(options);
  const mochaReportPath = temporaryProjectPath(options, 'mocha-output.json');
  const testConsole = startTestConsole(options, { collectsLines: true });
  const coverage =
    options.rerun === undefined ? startV8Coverage(options, command) : uncoveredRun(command);
  try {
    const result = spawnNodeTool({
      options,
      relativeToolPath: 'mocha/bin/mocha.js',
      nodeArguments: [...coverage.nodeArguments, ...command.nodeArguments],
      environment: { ...coverage.environment, ...testConsole.environment },
      arguments_: mochaArguments(options, command, {
        testFiles,
        mochaReportPath,
        consoleEnabled: testConsole.enabled,
        retries,
      }),
    });
    testConsole.finish();
    const run = finishedRun({
      report: mochaReport({ options, mochaReportPath, result, testFiles }),
      result,
      runnerName: RUNNER_NAMES.mocha,
    });
    if (!run.failed) {
      await coverage.write();
    }
    return run;
  } finally {
    removeTemporary(mochaReportPath);
    testConsole.remove();
    coverage.remove();
  }
}
