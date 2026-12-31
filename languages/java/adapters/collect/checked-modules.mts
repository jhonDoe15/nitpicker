import { readFinishedModules, readReportModules } from '../gradle-reports/report-modules.mts';
import {
  type FailedToolTasks,
  failedProjects,
  failedTasksByProject,
} from '../gradle-wrapper/partial/failed-tool-tasks.mts';
import {
  isOneProjectBuild,
  isPartOfLargerBuild,
} from '../../catalog/discovery/settings-scripts.mts';

type ReportPlace = {
  readonly reportBase: string;
  readonly preset: string;
  readonly projectRoot: string;
};
type ReportModules = ReturnType<typeof readReportModules>;

function finishedModules(
  failedTools: FailedToolTasks,
  { reportBase, preset }: ReportPlace,
): ReportModules | undefined {
  try {
    return readFinishedModules(reportBase, preset, {
      projects: failedProjects(failedTools),
      tasks: failedTasksByProject(failedTools),
    });
  } catch (error) {
    if (failedTools.stoppedAfterMinutes === undefined) {
      throw error;
    }
    return undefined;
  }
}

export function checkedModules(failedTools: FailedToolTasks, place: ReportPlace): ReportModules {
  if (failedTools.tasks.length === 0 && failedTools.stoppedAfterMinutes === undefined) {
    return readReportModules(place.reportBase, place.preset, place.projectRoot);
  }
  const report = finishedModules(failedTools, place);
  if (report === undefined || report.modules.length === 0) {
    throw failedTools.error instanceof Error
      ? failedTools.error
      : new Error(`The ${place.preset} preset failed in every Gradle project`);
  }
  return report;
}

export function missesModules(
  report: ReportModules,
  failedTools: FailedToolTasks,
  projectRoot: string,
): boolean {
  return (
    failedTools.stoppedAfterMinutes !== undefined ||
    report.skipped.length > 0 ||
    isPartOfLargerBuild(projectRoot)
  );
}

/**
 * Whether a Gradle run holds the whole build: one project, none failed or skipped, no settings
 * script that includes another project or build, and none above the folder that could make it
 * part of a larger build. A multi-project build is never whole here, since the report lists only
 * the projects that apply a Java or Kotlin plugin.
 */
export function isWholeBuild(
  report: ReportModules,
  failedTools: FailedToolTasks,
  projectRoot: string,
): boolean {
  return (
    failedTools.tasks.length === 0 &&
    failedTools.stoppedAfterMinutes === undefined &&
    report.skipped.length === 0 &&
    isOneProjectBuild(projectRoot, report.modules.length)
  );
}
