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
import { withRunListings } from './tooling/run-listings/run-listings.mts';
import { runSnapshotCli } from './command/snapshot.mts';
import { noticeDescriber, snapshotNotes } from './command/policy-review/notices.mts';
import { comparisonPolicy, snapshotPolicy } from './conventions/resolve.mts';
import { runGit } from './diff/git/repository/command.mts';
import { resolveComparison } from './diff/git/repository/git.mts';
import { detachLocalGitVariables } from './diff/git/environment/local-variables.mts';
import path from 'node:path';
import { clearDiffReports, outputRootFor } from './diff/reporting/reporters.mts';
import { selectComparisonAnalyzers } from './command/comparison/analyzers.mts';
import { runQualityDiff } from './diff/comparison/run-diff.mts';
import { fixAllFilesIfRequested, fixIfRequested } from './command/fix-request.mts';
import { runnerOptions } from './command/comparison/runner-options.mts';
import { applyRunProfile } from './quick/profile.mts';
import { labeledRun } from './labels/analyzer-labels.mts';
import { stagedCapture, withIndexFile } from './staged/capture-index.mts';
import { ignoredRulesNotes } from '../shared/custom-rules/settings.mts';
import { writeComparisonOutcome } from './command/comparison/outcome.mts';
import { baseSetupResolver } from './command/policy-review/base-setup.mts';
import { printedInformation } from './command/information/printed-information.mts';
import { languageCommand } from './languages/language-commands.mts';
import { runMonorepo } from './projects/run/monorepo.mts';
import { checkCommandOf } from './command/checks/check-cli.mts';
import { runScoped } from './projects/run/refusal.mts';
import { noProjectAdvice } from './projects/plan/suggested-projects.mts';
import { redirectToBundledTypeScriptApi } from '../languages/typescript/typescript-api/api-selection.mts';
import { fieldOf, listOf, numberOr, optionalText, textOf } from '../shared/values/readers.mts';
import {
  type ComparisonCli,
  type ConfiguredCli,
  comparisonBaseOf,
  resolveRunCacheStore,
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
import { emptySourcesErrors } from '../languages/typescript/preset/notices/empty-sources.mts';
import { describeFailure } from '../shared/messages/crashes/internal-error.mts';
import { withLanguages } from './languages/language-table.mts';
import { withProjectLanguage } from './configuration/project-language/project-languages.mts';

export function runCli(options: CliInput = {}): ExitCode {
  const detached = detachLocalGitVariables(process.env);
  const cli = withIndexFile(withCliDefaults(options, process), detached);
  const [name = ''] = cli.arguments_;
  const checkCommand = checkCommandOf(name) ?? languageCommand(name);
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
  try {
    if (name !== 'changelog') {
      Object.assign(cli.environment, redirectToBundledTypeScriptApi(cli.environment));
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
  const cli = withRunListings(configured);
  const target = resolveRunTarget({ ...cli, missingPathHint, noProjectAdvice });
  const currentProjectRoot = textOf(target.currentProjectRoot);
  const currentFolder =
    cli.currentProjectRoot === undefined
      ? realpathSync(cli.workingDirectory ?? process.cwd())
      : undefined;
  const scoped: ConfiguredCli = { ...cli, scope: target.scope, currentFolder };
  const monorepo: { readonly exitCode?: ExitCode; readonly extraCli?: object } = runMonorepo({
    cli: scoped,
    currentProjectRoot,
    runProject: runProjectOf(scoped),
  });
  return monorepo.exitCode ?? runSingle({ ...scoped, ...monorepo.extraCli }, currentProjectRoot);
}

function runSingle(cli: ConfiguredCli, currentProjectRoot: string): ExitCode {
  const config: NitpickerConfig = loadConfig(currentProjectRoot, { overlay: cli.configOverlay });
  return withLanguages([config.preset], () => runLoaded(cli, { currentProjectRoot, config }));
}

function runLoaded(
  cli: ConfiguredCli,
  { currentProjectRoot, config }: Pick<ConfiguredRun, 'currentProjectRoot' | 'config'>,
): ExitCode {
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
    setupErrors: emptySourcesErrors(config, currentProjectRoot, { headPolicy, ...options }),
  };
  writeNotes(cli.stderr, describeDisableCascade(presetSet, config));
  writeNotes(cli.stderr, ignoredRulesNotes(config.preset, currentProjectRoot));
  const selected = selectAnalyzers(setup.analyzers, options.analyzerNames);
  assertProjectPeers({
    projectRoot: currentProjectRoot,
    analyzers: selected,
    configuredRunner: config.tools?.tests?.runner,
  });
  const run = { currentProjectRoot, config, headPolicy, scope: cli.scope, setup };
  const exitCode: unknown = withRunLock(
    { projectRoot: currentProjectRoot, stderr: cli.stderr, projectKey: cli.projectKey },
    () => (options.all ? runSnapshot(cli, run) : runComparison(cli, run)),
  );
  return numberOr(exitCode, 2);
}

function sharedCapture(cli: ConfiguredCli): (() => string) | undefined {
  const commitSha = cli.sharedHeadWorktree?.commitSha;
  return commitSha === undefined ? undefined : () => commitSha;
}

function runSnapshot(cli: ConfiguredCli, run: ConfiguredRun): unknown {
  const { config, currentProjectRoot, headPolicy } = run;
  writeNotes(cli.stderr, snapshotNotes(config, headPolicy, currentProjectRoot));
  const snapshotHeadPolicy: unknown = snapshotPolicy({
    config,
    currentProjectRoot,
    headPolicy,
    stdout: cli.stdout,
  });
  const fixToolErrors = fixAllFilesIfRequested(cli, { ...run, headPolicy: snapshotHeadPolicy });
  return runSnapshotCli({
    options: cli.options,
    currentProjectRoot,
    currentFolder: cli.currentFolder,
    ...run.setup,
    headPolicy: snapshotHeadPolicy,
    stdout: cli.stdout,
    jsonOutput: cli.jsonOutput,
    stderr: cli.stderr,
    environment: cli.environment,
    runTasks: cli.runTasks,
    scope: run.scope,
    additionalToolErrors: fixToolErrors,
    sharedHeadWorktree: cli.sharedHeadWorktree,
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

function runComparisonCli(cli: ComparisonCli): unknown {
  const { options, currentProjectRoot, config } = cli;
  const repositoryRoot = realpathSync(
    runGit(currentProjectRoot, ['rev-parse', '--show-toplevel']).trim(),
  );
  const base = comparisonBaseOf(cli, repositoryRoot);
  const outputRoot = outputRootFor(currentProjectRoot, options.outputRoot, 'diff');
  const selection = selectComparisonAnalyzers(cli);
  const { analyzers } = selection;
  clearDiffReports(outputRoot);
  const headPolicy: unknown = comparisonPolicy({ ...cli, repositoryRoot, base }, resolveComparison);
  const fixResult: unknown = fixIfRequested(
    { ...cli, headPolicy, outputRoot },
    repositoryRoot,
    base,
  );
  const cacheStore = resolveRunCacheStore(cli);
  const requestedBaseRef: unknown = base.baseRef;
  const report = runQualityDiff({
    repositoryRoot,
    projectRelativePath: path.relative(repositoryRoot, currentProjectRoot) || '.',
    headProjectRoot: currentProjectRoot,
    requestedBaseRef,
    outputRoot,
    analyzers,
    ...selection.runFields,
    cacheStore,
    includeWorkingTree: true,
    captureHead: cli.captureHead,
    quick: cli.quick,
    staged: options.staged,
    additionalToolErrors: [...listOf(fieldOf(fixResult, 'toolErrors')), ...cli.setupErrors],
    configOverrides: describeConfigOverrides(config),
    headPolicy,
    resolveBaseSetup: baseSetupResolver(cli, config, headPolicy),
    describeNotices: noticeDescriber(config, headPolicy, currentProjectRoot),
    ...runnerOptions(cli),
  });
  return writeComparisonOutcome({ cli, report, base, outputRoot });
}

const invokedPath = process.argv[1];

if (invokedPath !== undefined && realpathSync(invokedPath) === import.meta.filename) {
  process.exitCode = await runCli();
}
