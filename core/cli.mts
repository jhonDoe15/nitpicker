#!/usr/bin/env node
import { runAggregateCli } from './diff/sharding/aggregate-shards.mts';
import { withCliDefaults } from './cli-defaults.mts';
import { selectAnalyzers } from './diff/execution/run-analyzers.mts';
import { runChangelogCommand } from './command/changelog/changelog.mts';
import { missingPathHint, parseArguments } from './command/arguments.mts';
import { SUBCOMMANDS } from './command/subcommands/subcommands.mts';
import { resolveRunTarget } from './scope/run-target.mts';
import { realpathSync } from 'node:fs';
import {
  describeConfigOverrides,
  describeDisableCascade,
  loadConfig,
} from './configuration/config.mts';
import { configuredWithTestFiles } from './command/comparison/test-file-policy.mts';
import { withRepositoryChecks } from './configuration/preset-analyzers.mts';
import { assertProjectPeers } from './init/preflight/project-peers.mts';
import { withRunLock } from './command/run-lock.mts';
import { referenceBuild } from '../shared/reference/ahead/build-ahead.mts';
import { withRunListings } from './tooling/run-listings/run-listings.mts';
import { runSnapshotCli } from './command/snapshot.mts';
import { type AheadCli, withCheckoutAhead } from './command/all-snapshot/ahead/run-ahead.mts';
import { snapshotNotes } from './command/policy-review/notices.mts';
import { snapshotPolicy } from './conventions/resolve.mts';
import { detachLocalGitVariables } from './diff/git/environment/local-variables.mts';
import { runComparisonCli } from './command/run/run-comparison.mts';
import { fixAllFilesIfRequested } from './command/fix-request.mts';
import { headAfterFixes } from './command/fix/fixed-head.mts';
import { applyRunProfile } from './quick/profile.mts';
import { labeledRun } from './labels/analyzer-labels.mts';
import { stagedCapture, withIndexFile } from './staged/capture-index.mts';
import { ignoredRulesNotes } from '../shared/custom-rules/settings.mts';
import { printedInformation } from './command/information/printed-information.mts';
import { runMonorepo } from './projects/run/monorepo.mts';
import { checkCommandOf } from './command/checks/check-cli.mts';
import { runScoped } from './projects/run/refusal.mts';
import { noProjectAdvice } from './projects/plan/suggested-projects.mts';
import { startProjectListing } from '../shared/project-files/project-files.mts';
import { withFrozenListings } from '../shared/project-files/scope/frozen-checks.mts';
import { fieldOf, numberOr, optionalText, textOf } from '../shared/values/readers.mts';
import {
  type ConfiguredCli,
  writeNotes,
  writePresetHint,
} from './command/comparison/run-context.mts';
import type {
  Cli,
  CliInput,
  CliOptions,
  ConfiguredRun,
  ExitCode,
  RunSetup,
} from './cli-context.mts';
import type { NitpickerConfig } from '../shared/values/config-types.mts';
import { describeFailure } from '../shared/messages/crashes/internal-error.mts';
import { diskHint } from '../shared/messages/disk/disk-hint.mts';
import { withRunLanguages } from './languages/language-table.mts';
import { withProjectLanguage } from './configuration/project-language/project-languages.mts';
import { typescriptRuntime } from './languages/typescript-runtime.mts';
import { assertEnvironmentSettings } from './configuration/environment/environment-settings.mts';
import { misnamedConfigNotes } from './configuration/environment/misnamed-config.mts';
import { runMemoryEnvironment } from '../shared/processes/memory/available-memory.mts';

function turnOffStores(arguments_: readonly string[], environment: object): void {
  if (arguments_.includes('--no-cache')) {
    Object.assign(environment, { NITPICKER_JAVA_RESULT_STORE: 'off' });
  }
}

export function runCli(options: CliInput = {}): ExitCode {
  const detached = detachLocalGitVariables(process.env);
  const cli = withIndexFile(withCliDefaults(options, process), detached);
  const [name = ''] = cli.arguments_;
  const checkCommand = checkCommandOf(name);
  if (checkCommand !== undefined) {
    return checkCommand({
      commandArguments: cli.arguments_.slice(1),
      stdout: cli.stdout,
      stderr: cli.stderr,
      environment: cli.environment,
    });
  }
  if (name === 'aggregate') {
    return runScoped(cli, 'aggregate', (scope) =>
      withProjectLanguage(scope, () =>
        runAggregateCli({
          arguments_: cli.arguments_.slice(1),
          ...scope,
          analyzers: cli.analyzers,
          stdout: cli.stdout,
          stderr: cli.stderr,
          environment: cli.environment,
        }),
      ),
    );
  }
  turnOffStores(cli.arguments_, cli.environment);
  try {
    if (name !== 'changelog') {
      Object.assign(
        cli.environment,
        typescriptRuntime.redirectToBundledTypeScriptApi(cli.environment),
        runMemoryEnvironment(cli.environment),
      );
    }
    const exitCode = runCommand(cli);
    return exitCode instanceof Promise ? reportedAfterLoading(cli, exitCode) : exitCode;
  } catch (error) {
    return reportedFailure(cli, error);
  }
}

async function reportedAfterLoading(cli: Cli, exitCode: Promise<number>): Promise<number> {
  try {
    return await exitCode;
  } catch (error) {
    return reportedFailure(cli, error);
  }
}

function reportedFailure(cli: Cli, error: unknown): number {
  const description = describeFailure(error) || 'unknown error';
  cli.stderr.write(`nitpicker failed: ${description}\n`);
  const hint = diskHint(error);
  if (hint !== undefined) {
    cli.stderr.write(`${hint}\n`);
  }
  if (wantsJson(cli.arguments_)) {
    cli.stdout.write(`${JSON.stringify({ status: 'error', exitCode: 2, error: description })}\n`);
  }
  return 2;
}

function wantsJson(commandLine: readonly string[]): boolean {
  const [name = ''] = commandLine;
  return !Object.hasOwn(SUBCOMMANDS, name) && commandLine.includes('--json');
}

function runCommand(cli: Cli): ExitCode {
  const [name = '', ...rest] = cli.arguments_;
  if (name === 'changelog') {
    return runChangelogCommand({ ...cli, arguments_: rest });
  }
  const subcommand = Object.hasOwn(SUBCOMMANDS, name) ? SUBCOMMANDS[name] : undefined;
  if (subcommand !== undefined) {
    return subcommand(cli, rest);
  }
  const options: CliOptions = parseArguments(cli.arguments_);
  const printed = printedInformation(options, cli);
  if (printed !== undefined) {
    return printed;
  }
  return runConfigured(
    options.json
      ? { ...cli, options, stdout: cli.stderr, jsonOutput: cli.stdout }
      : { ...cli, options },
  );
}

export function runProjectOf(
  cli: ConfiguredCli,
): (options: CliOptions, extraCli: { readonly currentProjectRoot: string }) => ExitCode {
  return (options, extraCli) =>
    runSingle({ ...cli, ...extraCli, options }, realpathSync(extraCli.currentProjectRoot));
}

function runConfigured(configured: ConfiguredCli): ExitCode {
  assertEnvironmentSettings(configured.environment);
  const cli = withRunListings(configured);
  const target = resolveRunTarget({ ...cli, missingPathHint, noProjectAdvice });
  const currentProjectRoot = textOf(target.currentProjectRoot);
  startProjectListing(currentProjectRoot);
  const currentFolder =
    cli.currentProjectRoot === undefined
      ? realpathSync(cli.workingDirectory ?? process.cwd())
      : undefined;
  const scoped: ConfiguredCli = { ...cli, scope: target.scope, currentFolder };
  writeNotes(cli.stderr, misnamedConfigNotes(currentProjectRoot));
  const monorepo: { readonly exitCode?: ExitCode; readonly extraCli?: object } = runMonorepo({
    cli: scoped,
    currentProjectRoot,
    runProject: runProjectOf(scoped),
  });
  return (
    monorepo.exitCode ??
    runSingle({ ...scoped, ...monorepo.extraCli, onlyProject: true }, currentProjectRoot)
  );
}

function runSingle(cli: ConfiguredCli, currentProjectRoot: string): ExitCode {
  const config: NitpickerConfig = loadConfig(currentProjectRoot, { overlay: cli.configOverlay });
  return withRunLanguages([config.preset], () => {
    if (cli.sharedHeadWorktree === undefined) {
      typescriptRuntime.startSourceWords(currentProjectRoot, config.preset);
    }
    if (cli.analyzers === undefined && cli.options.analyzerNames.length === 0) {
      typescriptRuntime.startTestFileFacts(currentProjectRoot, config);
    }
    const project = { currentProjectRoot, config };
    return withCheckoutAhead(cli, project, (ahead) => runWithAnalyzers(ahead, project));
  });
}

type LoadedProject = Pick<ConfiguredRun, 'currentProjectRoot' | 'config'>;

function configuredRun(
  cli: AheadCli,
  { currentProjectRoot, config }: LoadedProject,
): ConfiguredRun {
  const { options } = cli;
  writePresetHint(cli.stderr, config, currentProjectRoot);
  const { presetSet, headPolicy, analyzers } = configuredWithTestFiles(cli, {
    config,
    currentProjectRoot,
  });
  const profile = applyRunProfile(withRepositoryChecks(analyzers, cli.configOverlay), options);
  const setup: RunSetup = {
    ...labeledRun(profile, { ...options, preset: config.preset, stderr: cli.stderr }),
    captureHead: sharedCapture(cli) ?? stagedCapture(cli, currentProjectRoot),
    setupErrors: typescriptRuntime.emptySourcesErrors(config, currentProjectRoot, {
      headPolicy,
      ...options,
    }),
  };
  writeNotes(cli.stderr, describeDisableCascade(presetSet, config));
  writeNotes(cli.stderr, ignoredRulesNotes(config.preset, currentProjectRoot));
  const selected = selectAnalyzers(setup.analyzers, options.analyzerNames);
  assertProjectPeers({
    projectRoot: currentProjectRoot,
    analyzers: selected,
    configuredRunner: config.tools?.tests?.runner,
  });
  return { currentProjectRoot, config, headPolicy, scope: cli.scope, setup };
}

async function runWithAnalyzers(cli: AheadCli, project: LoadedProject): Promise<number> {
  const { currentProjectRoot } = project;
  const run = withFrozenListings(() => configuredRun(cli, project));
  const exitCode: unknown = await withRunLock(
    { projectRoot: currentProjectRoot, stderr: cli.stderr, projectKey: cli.projectKey },
    () => (cli.options.all ? runSnapshot(cli, run) : runComparison(cli, run)),
  );
  return numberOr(exitCode, 2);
}

function sharedCapture(cli: ConfiguredCli): (() => string) | undefined {
  const commitSha = cli.sharedHeadWorktree?.commitSha;
  return commitSha === undefined ? undefined : () => commitSha;
}

async function runSnapshot(cli: AheadCli, run: ConfiguredRun): Promise<unknown> {
  const { config, currentProjectRoot, headPolicy } = run;
  writeNotes(cli.stderr, snapshotNotes(config, headPolicy, currentProjectRoot));
  const snapshotHeadPolicy = withFrozenListings(() =>
    snapshotPolicy({ config, currentProjectRoot, headPolicy, stdout: cli.stdout }),
  );
  const fixResult = await fixAllFilesIfRequested(cli, {
    ...run,
    headPolicy: snapshotHeadPolicy,
  });
  if (cli.onlyProject === true && run.scope === undefined) {
    referenceBuild.allow();
  }
  return runSnapshotCli({
    options: cli.options,
    currentProjectRoot,
    currentFolder: cli.currentFolder,
    ...run.setup,
    headPolicy: cli.options.metrics
      ? snapshotHeadPolicy
      : { ...snapshotHeadPolicy, metrics: false },
    configOverrides: describeConfigOverrides(config),
    stdout: cli.stdout,
    jsonOutput: cli.jsonOutput,
    stderr: cli.stderr,
    environment: cli.environment,
    runTasks: cli.runTasks,
    scope: run.scope,
    additionalToolErrors: fixResult.toolErrors,
    ...headAfterFixes({ ...cli, ...run.setup }, fixResult),
    ahead: cli.ahead,
    build: { preset: config.preset, buildTool: optionalText(fieldOf(config.java, 'buildTool')) },
  });
}

function runComparison(cli: ConfiguredCli, run: ConfiguredRun): unknown {
  return runComparisonCli({
    ...cli,
    currentProjectRoot: run.currentProjectRoot,
    ...run.setup,
    injectedAnalyzers: cli.analyzers,
    config: run.config,
    headPolicy: run.headPolicy,
    scope: run.scope,
  });
}

const invokedPath = process.argv[1];

if (invokedPath !== undefined && realpathSync(invokedPath) === import.meta.filename) {
  process.exitCode = await runCli();
}
