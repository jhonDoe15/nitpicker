import path from 'node:path';
import {
  clearSnapshotReports,
  renderSnapshotConsoleSummary,
  writeSnapshotReports,
  renderRuleFilterSection as renderSnapshotRuleFilterSection,
} from '../snapshot/reporters.mts';
import { analyzerRunOptions, selectAnalyzers } from '../diff/execution/run-analyzers.mts';
import { headReport } from './all-snapshot/head-checkout.mts';
import { prepareShared } from '../diff/comparison/snapshots/dependencies.mts';
import type { SharedWorktree } from '../diff/comparison/snapshots/run-types.mts';
import { PACKAGE_ROOT } from '../tooling/tool-resolution.mts';
import { type QualitySnapshot, runQualitySnapshot } from '../snapshot/run-snapshot.mts';
import { colorEnabled, displayPath } from '../../shared/messages/terminal/terminal-text.mts';
import { realpathSync } from 'node:fs';
import { runGit } from '../diff/git/repository/command.mts';
import { writeGithubOutput } from '../diff/reporting/github/emit.mts';
import { captureWorkingTree } from '../diff/git/repository/git.mts';
import { runProfileSummary } from '../quick/summary.mts';
import { outputRootFor } from '../diff/reporting/reporters.mts';
import { assertHasCommit } from '../diff/git/repository/base-ref.mts';
import { runStamp } from '../diff/reporting/run-stamp/run-stamp.mts';
import { partialRunField, partialRunOf } from '../diff/reporting/partial-run/partial-run.mts';
import { failingHeadTests as failingTestsOf } from '../diff/reporting/failing-tests/failing-tests.mts';
import { snapshotJson } from '../diff/reporting/json-output/json-output.mts';
import type { TextOutput } from '../cli-context.mts';
import type { ProfiledAnalyzer } from '../../shared/values/analyzers.mts';
import { appendAll } from '../../shared/lists/lists.mts';
import { fieldOf, numberOr, objectOf, textOf } from '../../shared/values/readers.mts';
import { projectHeader } from './comparison/outcome.mts';
import { finishSnapshotResume, snapshotResume } from '../diff/cache/resume/snapshot-resume.mts';
import type { Scope } from '../scope/scope-findings.mts';
import type { LabelFilter } from '../labels/taxonomy.mts';
import type { HeadBuild } from '../languages/descriptors.mts';
import { typescriptRuntime } from '../languages/typescript-runtime.mts';

type SnapshotCli = {
  readonly options: {
    readonly analyzerNames: readonly string[];
    readonly ruleFilters: readonly string[];
    readonly details: boolean;
    readonly staged: boolean;
    readonly outputRoot?: string;
    readonly cache: boolean;
  };
  readonly currentProjectRoot: string;
  readonly currentFolder?: string | undefined;
  readonly analyzers: readonly ProfiledAnalyzer[];
  readonly quick: unknown;
  readonly configOverrides: readonly string[];
  readonly captureHead?: unknown;
  readonly headPolicy: unknown;
  readonly stdout: TextOutput;
  readonly stderr: TextOutput;
  readonly jsonOutput?: TextOutput | undefined;
  readonly environment: NodeJS.ProcessEnv;
  readonly runTasks: unknown;
  readonly scope: Scope | undefined;
  readonly labels?: LabelFilter | undefined;
  readonly setupErrors: readonly object[];
  readonly additionalToolErrors: readonly unknown[];
  readonly sharedHeadWorktree?: SharedWorktree | undefined;
  readonly build: HeadBuild;
};

type SnapshotReport = QualitySnapshot;

type Capture = (repositoryRoot: string, headSha: string) => unknown;

type WorktreeRun = {
  readonly snapshotRoot: string;
  readonly selectedAnalyzers: readonly unknown[];
  readonly currentProjectRoot: string;
  readonly headPolicy: unknown;
  readonly scope: Scope | undefined;
  readonly setupErrors: readonly object[];
  readonly sharedHead?: SharedWorktree | undefined;
};

function isCapture(value: unknown): value is Capture {
  return typeof value === 'function';
}

function stderrWarning(stderr: TextOutput): (message: string) => void {
  return (message) => {
    stderr.write(`nitpicker: ${message}\n`);
  };
}

type SnapshotRun = ReturnType<typeof capturedRun> & {
  readonly selectedAnalyzers: readonly unknown[];
  readonly outputRoot: string;
};

function snapshotWorktreeRunner(
  cli: SnapshotCli,
  { relativeProjectPath, resume, selectedAnalyzers, outputRoot }: SnapshotRun,
) {
  return (worktreeRoot: string, head: SharedWorktree | undefined): Promise<SnapshotReport> =>
    runInSnapshotWorktree(
      {
        ...cli,
        snapshotRoot: path.join(worktreeRoot, relativeProjectPath),
        selectedAnalyzers,
        sharedHead: head,
      },
      {
        ...analyzerRunOptions({ outputRoot, runTasks: cli.runTasks }),
        labels: cli.labels,
        resume,
        environment: cli.environment,
      },
    );
}

export async function runSnapshotCli(cli: SnapshotCli): Promise<number> {
  const { options, currentProjectRoot, analyzers } = cli;
  const outputRoot = textOf(outputRootFor(currentProjectRoot, options.outputRoot, 'snapshot'));
  const selectedAnalyzers = selectAnalyzers(analyzers, options.analyzerNames);
  if (selectedAnalyzers.length === 0) {
    throw new Error('No quality analyzers are configured.');
  }
  clearSnapshotReports(outputRoot);
  const stamp = runStamp({ projectRoot: currentProjectRoot, outputRoot });

  const captured = capturedRun(cli, selectedAnalyzers);
  const { repositoryRoot, relativeProjectPath, capturedSha, snapshot, resume } = captured;
  const sharedHead =
    cli.sharedHeadWorktree?.commitSha === capturedSha ? cli.sharedHeadWorktree : undefined;
  const report = await headReport(
    {
      repositoryRoot,
      relativeProjectPath,
      snapshot,
      sharedHead,
      build: cli.build,
      environment: cli.environment,
    },
    snapshotWorktreeRunner(cli, { ...captured, selectedAnalyzers, outputRoot }),
  );
  addToolErrors(report, cli.additionalToolErrors);
  Object.assign(
    report.summary,
    { headSha: capturedSha },
    stamp,
    partialRunField(partialRunOf(options.analyzerNames, analyzers, selectedAnalyzers)),
    runProfileSummary({ quick: cli.quick, staged: options.staged }),
    { projectPath: relativeProjectPath.split(path.sep).join('/') },
  );
  writeAndFinish(report, { outputRoot, relativeProjectPath, repositoryRoot, resume });
  return writeSnapshotOutcome(cli, report, outputRoot);
}

function capturedRun(cli: SnapshotCli, selectedAnalyzers: readonly unknown[]) {
  const captured = captureSnapshot(
    cli.currentProjectRoot,
    isCapture(cli.captureHead) ? cli.captureHead : captureWorkingTree,
  );
  const { repositoryRoot, relativeProjectPath, capturedSha } = captured;
  return {
    ...captured,
    snapshot: {
      commitSha: textOf(capturedSha),
      directoryName: 'head',
      warn: stderrWarning(cli.stderr),
    },
    resume: snapshotResume({
      ...cli,
      repositoryRoot,
      relativeProjectPath,
      capturedSha: textOf(capturedSha),
      analyzers: selectedAnalyzers,
    }),
  };
}

function writeAndFinish(
  report: SnapshotReport,
  place: {
    readonly outputRoot: string;
    readonly relativeProjectPath: string;
    readonly repositoryRoot: string;
    readonly resume: unknown;
  },
): void {
  writeSnapshotReports(place.outputRoot, report, {
    projectPath: place.relativeProjectPath,
    repositoryRoot: place.repositoryRoot,
  });
  finishSnapshotResume(place.resume, report.toolErrors);
}

function addToolErrors(report: SnapshotReport, errors: readonly unknown[]): void {
  if (errors.length === 0) {
    return;
  }
  const existing = report.toolErrors.splice(0);
  const added = errors.map((error) => ({ ...objectOf(error), path: '' }));
  appendAll(appendAll(report.toolErrors, added), existing);
  Object.assign(report.summary, { overallStatus: 'tool-error' });
}

function writeSnapshotOutcome(
  cli: SnapshotCli,
  report: SnapshotReport,
  outputRoot: string,
): number {
  const { stdout, jsonOutput } = cli;
  if (jsonOutput === undefined) {
    stdout.write(projectHeader(cli.currentFolder, cli.currentProjectRoot));
    stdout.write(
      renderSnapshotConsoleSummary(report, {
        diagnosticsPath: displayPath(path.join(outputRoot, 'report.txt')),
        color: colorEnabled(stdout, cli.environment),
        details: cli.options.details,
        projectRoot: cli.currentProjectRoot,
      }),
    );
  }
  stdout.write(textOf(renderSnapshotRuleFilterSection(report, cli.options.ruleFilters)));
  writeGithubOutput({
    kind: 'snapshot',
    report,
    projectRoot: cli.currentProjectRoot,
    environment: cli.environment,
    stdout,
    stderr: cli.stderr,
  });
  const exitCode = snapshotExitCode(report);
  jsonOutput?.write(textOf(snapshotJson({ report, outputRoot, exitCode })));
  return exitCode;
}

function snapshotExitCode({ summary, toolErrors }: SnapshotReport): number {
  if (
    numberOr(fieldOf(summary, 'enforceableFindings'), 0) > 0 ||
    failingTestsOf(toolErrors).length > 0
  ) {
    return 1;
  }
  return fieldOf(summary, 'overallStatus') === 'tool-error' ? 2 : 0;
}

async function runInSnapshotWorktree(
  {
    snapshotRoot,
    selectedAnalyzers,
    currentProjectRoot,
    headPolicy,
    scope,
    setupErrors,
    sharedHead,
  }: WorktreeRun,
  execution: object,
): Promise<SnapshotReport> {
  const needsDependencies = selectedAnalyzers.some(
    (analyzer) => fieldOf(analyzer, 'requiresDependencies') === true,
  );
  const dependencies = needsDependencies
    ? prepareShared(
        { projectRoot: snapshotRoot, liveProjectRoot: currentProjectRoot, toolRoot: PACKAGE_ROOT },
        sharedHead,
        'head',
      )
    : undefined;
  try {
    return await runQualitySnapshot({
      analyzers: selectedAnalyzers,
      projectRoot: snapshotRoot,
      policyRoot: snapshotRoot,
      toolRoot: PACKAGE_ROOT,
      liveProjectRoot: currentProjectRoot,
      headPolicy: objectOf(headPolicy),
      scope,
      setupErrors,
      ...execution,
    });
  } finally {
    typescriptRuntime.removeSnapshotDependencies(dependencies);
  }
}

function captureSnapshot(
  currentProjectRoot: string,
  capture: Capture,
): {
  readonly repositoryRoot: string;
  readonly relativeProjectPath: string;
  readonly capturedSha: unknown;
} {
  const repositoryRoot = realpathSync(
    runGit(currentProjectRoot, ['rev-parse', '--show-toplevel']).trim(),
  );
  const relativeProjectPath = path.relative(repositoryRoot, currentProjectRoot) || '.';
  assertHasCommit(repositoryRoot);
  const headSha = runGit(repositoryRoot, ['rev-parse', 'HEAD^{commit}']).trim();
  const capturedSha = capture(repositoryRoot, headSha);
  return { repositoryRoot, relativeProjectPath, capturedSha };
}
