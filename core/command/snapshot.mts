import path from 'node:path';
import {
  clearSnapshotReports,
  renderSnapshotConsoleSummary,
  writeSnapshotReports,
  renderRuleFilterSection as renderSnapshotRuleFilterSection,
} from '../snapshot/reporters.mts';
import { analyzerRunOptions, selectAnalyzers } from '../diff/execution/run-analyzers.mts';
import { isSparseWorktree, withNamedTemporaryWorktree } from '../diff/git/repository/worktree.mts';
import { gradleHeadCone } from '../../languages/java/catalog/discovery/head-cone.mts';
import { removeSnapshotDependencies } from '../../languages/typescript/adapters/static-checks/dependencies.mts';
import { prepareShared } from '../diff/comparison/snapshots/dependencies.mts';
import type { SharedWorktree } from '../diff/comparison/snapshots/run-types.mts';
import { PACKAGE_ROOT } from '../tooling/tool-resolution.mts';
import { type QualitySnapshot, runQualitySnapshot } from '../snapshot/run-snapshot.mts';
import {
  colorEnabled as untypedColorEnabled,
  displayPath as untypedDisplayPath,
} from '../../shared/messages/terminal/terminal-text.mts';
import { realpathSync } from 'node:fs';
import { runGit } from '../diff/git/repository/command.mts';
import { writeGithubOutput } from '../diff/reporting/github/emit.mts';
import { captureWorkingTree } from '../diff/git/repository/git.mts';
import { runProfileSummary } from '../quick/summary.mts';
import { outputRootFor } from '../diff/reporting/reporters.mts';
import { assertHasCommit } from '../diff/git/repository/base-ref.mts';
import { runStamp as untypedRunStamp } from '../diff/reporting/run-stamp/run-stamp.mts';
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

const displayPath: (absolutePath: string) => string = untypedDisplayPath;
const colorEnabled: (stream: unknown, environment: NodeJS.ProcessEnv) => boolean =
  untypedColorEnabled;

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
  readonly additionalToolErrors?: readonly unknown[];
  readonly sharedHeadWorktree?: SharedWorktree | undefined;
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

const runStampOf: (request: {
  readonly projectRoot: string;
  readonly outputRoot: string;
}) => object = untypedRunStamp;
const capturedTree: Capture = captureWorkingTree;

function isCapture(value: unknown): value is Capture {
  return typeof value === 'function';
}

function stderrWarning(stderr: TextOutput): (message: string) => void {
  return (message) => {
    stderr.write(`nitpicker: ${message}\n`);
  };
}

export function runSnapshotCli(cli: SnapshotCli): number {
  const { options, currentProjectRoot, analyzers, headPolicy, runTasks, scope, setupErrors } = cli;
  const outputRoot = textOf(outputRootFor(currentProjectRoot, options.outputRoot, 'snapshot'));
  const selectedAnalyzers = selectAnalyzers(analyzers, options.analyzerNames);
  if (selectedAnalyzers.length === 0) {
    throw new Error('No quality analyzers are configured.');
  }
  clearSnapshotReports(outputRoot);
  const stamp = runStampOf({ projectRoot: currentProjectRoot, outputRoot });

  const { repositoryRoot, relativeProjectPath, capturedSha, snapshot, resume } = capturedRun(
    cli,
    selectedAnalyzers,
  );
  const sharedHead =
    cli.sharedHeadWorktree?.commitSha === capturedSha ? cli.sharedHeadWorktree : undefined;
  function inSnapshot(worktreeRoot: string, head: SharedWorktree | undefined): SnapshotReport {
    return runInSnapshotWorktree(
      {
        snapshotRoot: path.join(worktreeRoot, relativeProjectPath),
        selectedAnalyzers,
        currentProjectRoot,
        headPolicy,
        scope,
        setupErrors,
        sharedHead: head,
      },
      { ...analyzerRunOptions({ outputRoot, runTasks }), labels: cli.labels, resume },
    );
  }
  const report = headReport(
    { repositoryRoot, relativeProjectPath, snapshot, sharedHead },
    inSnapshot,
  );
  addToolErrors(report, cli.additionalToolErrors ?? []);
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

type HeadCheckout = {
  readonly repositoryRoot: string;
  readonly relativeProjectPath: string;
  readonly snapshot: {
    readonly commitSha: string;
    readonly directoryName: string;
    readonly warn: (message: string) => void;
  };
  readonly sharedHead: SharedWorktree | undefined;
};
type InSnapshot = (worktreeRoot: string, head: SharedWorktree | undefined) => SnapshotReport;
type CheckedOutReport = { readonly report: SnapshotReport; readonly sparse: boolean };

const MISSING_FILE =
  /\b(?:does not exist|doesn't exist|No such file or directory|(?:FileNotFound|NoSuchFile)Exception)\b/u;
const NAMES_PATH = /[/\\]/u;
const COMPILER_ERROR = /: error: /u;

// A tool that stopped on a path it could not find; a compiler error about a missing package is
// the code's own.
function missesFile(report: SnapshotReport): boolean {
  return report.toolErrors.some((error) =>
    textOf(fieldOf(error, 'message'))
      .split('\n')
      .some(
        (line) => MISSING_FILE.test(line) && NAMES_PATH.test(line) && !COMPILER_ERROR.test(line),
      ),
  );
}

function sparseRun(
  { repositoryRoot, relativeProjectPath, snapshot, sharedHead }: HeadCheckout,
  inSnapshot: InSnapshot,
): CheckedOutReport {
  if (sharedHead !== undefined) {
    return {
      report: inSnapshot(sharedHead.root, sharedHead),
      sparse: isSparseWorktree(sharedHead.root),
    };
  }
  const folder = relativeProjectPath.split(path.sep).join('/');
  const { cone, note } = gradleHeadCone(repositoryRoot, folder);
  if (note !== undefined) {
    snapshot.warn(note);
  }
  const request = { ...snapshot, cone: cone === undefined ? undefined : [cone] };
  return withNamedTemporaryWorktree(repositoryRoot, request, (root) => ({
    report: inSnapshot(root, undefined),
    sparse: cone !== undefined,
  }));
}

/**
 * Runs the analyzers in the head checkout, sparse when the build allows it, and once more in a
 * full checkout when a tool stopped on a missing path, since the sparse checkout may have left out
 * a file the build reads.
 */
function headReport(checkout: HeadCheckout, inSnapshot: InSnapshot): SnapshotReport {
  const { report, sparse } = sparseRun(checkout, inSnapshot);
  if (!(sparse && missesFile(report))) {
    return report;
  }
  const folder = checkout.relativeProjectPath.split(path.sep).join('/');
  checkout.snapshot.warn(
    `a tool stopped on a missing path in the sparse head checkout of ${folder}; ran it again in a full checkout`,
  );
  return withNamedTemporaryWorktree(checkout.repositoryRoot, checkout.snapshot, (root) =>
    inSnapshot(root, undefined),
  );
}

function capturedRun(cli: SnapshotCli, selectedAnalyzers: readonly unknown[]) {
  const captured = captureSnapshot(
    cli.currentProjectRoot,
    isCapture(cli.captureHead) ? cli.captureHead : capturedTree,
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

function runInSnapshotWorktree(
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
): SnapshotReport {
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
    return runQualitySnapshot({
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
    removeSnapshotDependencies(dependencies);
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
