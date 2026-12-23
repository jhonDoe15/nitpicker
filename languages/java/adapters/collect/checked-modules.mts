import { readFileSync, statSync } from 'node:fs';
import path from 'node:path';
import { readFinishedModules, readReportModules } from '../gradle-reports/report-modules.mts';
import {
  type FailedToolTasks,
  failedProjects,
  failedTasksByProject,
} from '../gradle-wrapper/partial/failed-tool-tasks.mts';
import { ancestorDirectories } from '../../../../shared/filesystem.mts';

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

const SETTINGS = ['settings.gradle', 'settings.gradle.kts'];

function ancestorsOf(directory: string): string[] {
  return ancestorDirectories(directory).slice(1);
}

function settingsOf(directory: string): { readonly found: boolean; readonly includes: boolean } {
  const texts = SETTINGS.map((name) => path.join(directory, name))
    .filter((file) => statSync(file, { throwIfNoEntry: false })?.isFile() === true)
    .map((file) => readFileSync(file, 'utf8'));
  return { found: texts.length > 0, includes: texts.some((text) => /\binclude/u.test(text)) };
}

/**
 * Whether a module that could use this run's classes was left out: a module failed or was
 * skipped, the run was stopped, or the folder is part of a larger build.
 */
export function missesModules(
  report: ReportModules,
  failedTools: FailedToolTasks,
  projectRoot: string,
): boolean {
  const root = path.resolve(projectRoot);
  return (
    failedTools.stoppedAfterMinutes !== undefined ||
    report.skipped.length > 0 ||
    (!settingsOf(root).found && ancestorsOf(root).some((directory) => settingsOf(directory).found))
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
  const root = path.resolve(projectRoot);
  const above = ancestorsOf(root);
  return (
    failedTools.tasks.length === 0 &&
    failedTools.stoppedAfterMinutes === undefined &&
    report.skipped.length === 0 &&
    report.modules.length === 1 &&
    !settingsOf(root).includes &&
    !above.some((directory) => settingsOf(directory).found)
  );
}
