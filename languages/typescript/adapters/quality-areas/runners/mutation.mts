import { runScopedMutation } from '../test-weakening/scoped-mutation.mts';
import { configuredTargets, MUTATION_REPORT_PATH } from './scope/mutation-scope.mts';
import {
  type CreatedFiles,
  STRYKER_CONFIG_PATH,
  createdFilesTracker,
  installMutationCompanion,
  installStrykerTsconfig,
  mutatePatterns,
  rebaseMutationConfig,
  strykerRunConfig,
  writeTemporaryFile,
} from './stryker/stryker-config.mts';
import {
  keepingProjectTypeScriptInTests,
  redirectedForChecker,
} from './stryker/project-typescript.mts';
import { withProcessListing } from './stryker/ps-stand-in.mts';
import {
  fieldOf,
  fieldsOf,
  parseJson,
  optionalText,
} from '../../../../../shared/values/readers.mts';
import { importPolicyModule, relativeProjectPath, runNodeTool } from '../typed/tooling.mts';
import path from 'node:path';
import { readFileSync, writeFileSync } from 'node:fs';
import { rm } from 'node:fs/promises';
import type { Finding } from '../../static-checks/shared.mts';
import type { QualityAreaOptions } from '../typed/area-types.mts';
import { toolErrorFinding } from '../reporting/test-report.mts';
import { mutationSkipFor } from './skips/mutation-skips.mts';
import {
  uninstrumentedFile,
  uninstrumentedNote,
  withoutMutatedFile,
} from './skips/uninstrumented.mts';
import {
  CRACO_JEST_CONFIG,
  cracoJestConfigText,
  mutationRunnerConfig,
  unsupportedMutationRunner,
} from '../../test-runners/mutation-runner-config.mts';
import { runnableTestFiles } from '../../test-runners/test-run.mts';
import { projectTestRunner } from '../../test-runners/typed/runner-tools.mts';
import type { RunnerCommand, TestRunner } from '../../test-runners/typed/runner-types.mts';
import {
  mutationCheckerConfig,
  strykerNativePreviewLoads,
  mutationCheckerEngine,
} from '../../mutation-checker/native-checker.mts';
import {
  type MutationOutcome,
  type MutationReport,
  layeredStrykerConfig,
} from '../typed/mutation.mts';
import { readHeadPolicy, readLayout } from '../../../preset/head-policy.mts';
import { withoutProjectIgnoredMutants } from '../../../preset/project-configs/stryker-project-config.mts';
import type { StrykerConfig } from '../../../preset/project-configs/project-config-types.mts';
import { normalizeMutation, withUnreachedMutantsUncovered } from '../reporting/tests.mts';
import { withMutationSourceHashes } from '../reporting/source-hashes.mts';

type StrykerCommandRunner = typeof runStryker;

type StrykerRun = {
  readonly options: QualityAreaOptions;
  readonly sourceConfig: StrykerConfig;
  readonly targets: readonly string[] | undefined;
  readonly createdFiles: CreatedFiles;
  readonly testRunner: TestRunner;
};

const UNSUPPORTED_RUNNER_RULE = 'mutation-unsupported-runner';

export function runMutation(options: QualityAreaOptions): Promise<Finding[]> {
  return runScopedMutation(options, {
    layout: readLayout(),
    exceptions: readHeadPolicy().exceptions,
    mutationReport,
    normalize: normalizeMutation,
  });
}

export async function mutationReport(
  options: QualityAreaOptions,
  targets: readonly string[] | undefined,
  stryker: StrykerCommandRunner = runStryker,
): Promise<MutationOutcome> {
  const testRunner = projectTestRunner(options);
  const unsupported = unsupportedMutationRunner(options, testRunner.runner);
  if (unsupported !== undefined) {
    return {
      skipped: [
        toolErrorFinding(options, {
          rule: UNSUPPORTED_RUNNER_RULE,
          message: unsupported,
          anchor: undefined,
        }),
      ],
    };
  }
  const loaded = await importPolicyModule(
    options,
    STRYKER_CONFIG_PATH,
    `?run=${Date.now().toString()}`,
  );
  const sourceConfig = fieldsOf(fieldOf(loaded, 'default'));
  return targets !== undefined &&
    configuredTargets(targets, mutatePatterns(sourceConfig)).length === 0
    ? { report: { files: {} } }
    : strykerReport(options, { sourceConfig, targets, testRunner, stryker });
}

async function strykerReport(
  options: QualityAreaOptions,
  {
    sourceConfig,
    targets,
    testRunner,
    stryker,
  }: Omit<StrykerRun, 'options' | 'createdFiles'> & { readonly stryker: StrykerCommandRunner },
): Promise<MutationOutcome> {
  const configPath = path.join(options.projectRoot, '.nitpicker-diff-stryker.config.mjs');
  const createdFiles = createdFilesTracker();
  try {
    const written = await writeStrykerConfig({
      options,
      sourceConfig,
      targets,
      configPath,
      createdFiles,
      testRunner,
    });
    const run = runStrykerOnce(options, configPath, { ...written, stryker });
    if (run.skipped !== undefined) {
      return { skipped: run.skipped };
    }
    return {
      report: withMutationSourceHashes(
        withoutProjectIgnoredMutants(
          readMutationReport(options.projectRoot, fieldOf(run.config, 'coverageAnalysis')),
          run.config,
        ),
        options.projectRoot,
      ),
      notes: run.notes,
    };
  } finally {
    await Promise.all(createdFiles.paths().map((filePath) => rm(filePath, { force: true })));
  }
}

async function runnerConfig({
  options,
  sourceConfig,
  targets,
  createdFiles,
  testRunner,
}: StrykerRun): Promise<StrykerConfig> {
  const { tsconfigPath, baselineErrors, native } = await installStrykerTsconfig(options, {
    sourceRelativePath: optionalText(fieldOf(sourceConfig, 'tsconfigFile')),
    createdFiles,
    engine: mutationCheckerEngine(targets),
  });
  function withChecker(config: StrykerConfig): StrykerConfig {
    return mutationCheckerConfig(config, {
      baselineErrors,
      native,
      previewLoads: strykerNativePreviewLoads(),
    });
  }
  const tsconfigFile = relativeProjectPath(options.projectRoot, tsconfigPath);
  if (testRunner.command.launcher === 'craco') {
    const cracoConfigPath = path.join(options.projectRoot, CRACO_JEST_CONFIG);
    writeTemporaryFile(cracoConfigPath, cracoJestConfigText(), createdFiles);
  }
  if (testRunner.runner !== 'vitest') {
    return withChecker(
      mutationRunnerConfig({
        options,
        runner: testRunner.runner,
        command: testRunner.command,
        testFiles: runnableTestFiles(options),
        sourceConfig: { ...sourceConfig, tsconfigFile },
      }),
    );
  }
  const vitestConfigPath = installMutationCompanion(
    options,
    [
      optionalText(fieldOf(fieldOf(sourceConfig, 'vitest'), 'configFile')),
      '.nitpicker-diff-stryker.vitest.config.ts',
    ],
    createdFiles,
  );
  return withChecker(
    rebaseMutationConfig(sourceConfig, {
      tsconfigFile,
      vitestConfigFile: relativeProjectPath(options.projectRoot, vitestConfigPath),
    }),
  );
}

async function writeStrykerConfig({
  options,
  sourceConfig,
  targets,
  configPath,
  createdFiles,
  testRunner,
}: StrykerRun & { readonly configPath: string }): Promise<{
  readonly command: RunnerCommand;
  readonly config: StrykerConfig;
}> {
  const config = keepingProjectTypeScriptInTests(
    strykerRunConfig(
      layeredStrykerConfig(
        await runnerConfig({ options, sourceConfig, targets, createdFiles, testRunner }),
        options.environment,
      ),
      { snapshot: options.snapshot, targets },
    ),
  );
  writeTemporaryFile(
    configPath,
    `export default ${JSON.stringify(config, null, 2)};\n`,
    createdFiles,
  );
  return { command: testRunner.command, config };
}

type StrykerOutcome =
  | { readonly skipped: Finding[]; readonly config?: undefined; readonly notes?: undefined }
  | { readonly skipped?: undefined; readonly config: StrykerConfig; readonly notes: Finding[] };

function runStrykerOnce(
  options: QualityAreaOptions,
  configPath: string,
  written: {
    readonly command: RunnerCommand;
    readonly config: StrykerConfig;
    readonly stryker: StrykerCommandRunner;
  },
): StrykerOutcome {
  try {
    written.stryker(options, configPath, written.command);
    return { config: written.config, notes: [] };
  } catch (error) {
    const failure = error instanceof Error ? uninstrumentedFile(error.message) : undefined;
    const config = failure && withoutMutatedFile(written.config, failure.file);
    if (failure === undefined || config === undefined) {
      return { skipped: explainedSkip(options, error) };
    }
    writeFileSync(configPath, `export default ${JSON.stringify(config, null, 2)};\n`);
    try {
      written.stryker(options, configPath, written.command);
    } catch (retryError) {
      return { skipped: explainedSkip(options, retryError) };
    }
    return { config, notes: [uninstrumentedNote(options.analyzerName, failure)] };
  }
}

function runStryker(options: QualityAreaOptions, configPath: string, command: RunnerCommand): void {
  runNodeTool({
    options,
    relativeToolPath: '@stryker-mutator/core/bin/stryker.js',
    arguments_: ['run', configPath],
    environment: withProcessListing(redirectedForChecker(command.environment), {
      inheritedPath: options.environment['PATH'],
    }),
    acceptedStatuses: [0],
  });
}

function explainedSkip(options: QualityAreaOptions, error: unknown): Finding[] {
  const skip =
    error instanceof Error ? mutationSkipFor(error.message, options.snapshot) : undefined;
  if (skip === undefined) {
    throw error;
  }
  return [toolErrorFinding(options, skip)];
}

function isMutationReport(value: unknown): value is MutationReport {
  return typeof value === 'object' && value !== null;
}

function readMutationReport(projectRoot: string, coverageAnalysis: unknown): MutationReport {
  const report = parseJson(readFileSync(path.join(projectRoot, MUTATION_REPORT_PATH), 'utf8'));
  if (!isMutationReport(report)) {
    throw new TypeError('The mutation report is not an object');
  }
  return withUnreachedMutantsUncovered(report, coverageAnalysis);
}
