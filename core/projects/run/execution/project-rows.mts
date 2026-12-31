import path from 'node:path';
import { clearDiffReports } from '../../../diff/reporting/reporters.mts';
import { clearSnapshotReports } from '../../../snapshot/reporters.mts';
import { reportFolder } from '../../plan/project-entry.mts';
import { projectHeading } from '../../report/console.mts';
import { outcomeOf, writeFailureReport } from '../../report/outcome.mts';
import type { SharedWorktree } from '../../../diff/comparison/snapshots/run-types.mts';
import type {
  Comparison,
  MonorepoCli,
  PlanProject,
  ProjectCli,
  ProjectOutcome,
  ProjectRow,
  RunProject,
} from '../../project-types.mts';

export type SharedBase = {
  readonly worktree: SharedWorktree;
  readonly sharers: ReadonlySet<string>;
};
export type RunContext = {
  readonly cli: MonorepoCli;
  readonly runProject: RunProject;
  readonly outputRoot: string;
  readonly comparison: Comparison;
  readonly analyzers: ReadonlyMap<string, readonly string[]>;
  readonly sharedBase?: SharedBase | undefined;
  readonly sharedHead?: SharedBase | undefined;
};
export type Extras = { readonly options: object; readonly cli: ProjectCli };
export type SelectedRun = { readonly reportRoot: string; readonly extras: Extras };

export function clearReports(reportRoot: string): void {
  clearDiffReports(reportRoot);
  clearSnapshotReports(reportRoot);
}

export function failedOutcome(
  project: PlanProject,
  reportRoot: string,
  message: string,
): ProjectOutcome {
  writeFailureReport(reportRoot, project.path, message);
  return outcomeOf({ exitCode: 2, reportRoot, error: message });
}

async function runSelected(
  project: PlanProject,
  { cli, runProject }: RunContext,
  run: SelectedRun,
): Promise<ProjectOutcome> {
  const { reportRoot, extras } = run;
  cli.stdout.write(projectHeading(project));
  clearReports(reportRoot);
  try {
    const options = { ...cli.options, ...extras.options, outputRoot: reportRoot };
    const exitCode = await runProject(options, extras.cli);
    return outcomeOf({ exitCode, reportRoot, error: undefined });
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    cli.stderr.write(`nitpicker failed in ${project.path}: ${message}\n`);
    return failedOutcome(project, reportRoot, message);
  }
}

function worktreeSharedWith(
  shared: SharedBase | undefined,
  project: PlanProject,
): SharedWorktree | undefined {
  return shared?.sharers.has(project.path) === true ? shared.worktree : undefined;
}

export function extrasOf(
  project: PlanProject,
  {
    comparison,
    analyzers,
    sharedBase,
    sharedHead,
  }: Pick<RunContext, 'comparison' | 'analyzers' | 'sharedBase' | 'sharedHead'>,
): Extras {
  const baseProject = comparison.basePlan?.projects.find(
    ({ path: folder }) => folder === project.path,
  );
  const names = analyzers.get(project.path);
  const sharedHeadWorktree = worktreeSharedWith(sharedHead, project);
  return {
    options: names === undefined ? {} : { analyzerNames: names },
    cli: {
      currentProjectRoot: project.absolute,
      configOverlay: project.overlay,
      singleProject: true,
      sharedBase: comparison.base,
      baseConfigOverlay: baseProject?.overlay,
      projectKey: project.folder === project.path ? undefined : project.path,
      sharedBaseWorktree: worktreeSharedWith(sharedBase, project),
      sharedHeadWorktree,
      sharedComparison: sharedHeadWorktree === undefined ? undefined : comparison.resolved,
    },
  };
}

export function selectedRunOf(row: ProjectRow, context: RunContext): SelectedRun {
  const reportRoot = path.join(context.outputRoot, reportFolder(row.project.path));
  const own = extrasOf(row.project, context);
  return { reportRoot, extras: { ...own, cli: { ...own.cli, currentFolder: undefined } } };
}

async function runRow(row: ProjectRow, context: RunContext): Promise<ProjectRow> {
  const run = selectedRunOf(row, context);
  if (!row.selection.selected) {
    clearReports(run.reportRoot);
    return row;
  }
  return { ...row, outcome: await runSelected(row.project, context, run) };
}

export async function runRowsInTurn(
  rows: readonly ProjectRow[],
  context: RunContext,
): Promise<readonly ProjectRow[]> {
  const finished: ProjectRow[] = [];
  for (const row of rows) {
    finished.push(await runRow(row, context));
  }
  return finished;
}
