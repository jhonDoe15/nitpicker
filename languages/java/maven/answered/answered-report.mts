import path from 'node:path';
import { fieldOf, fieldsOf, listOf, textOf } from '../../../../shared/values/readers.mts';
import type { AnsweredModule } from '../../builds/gradle-answer/read-answer.mts';
import {
  mavenReportProjects,
  moduleReport,
  prefixedRoots,
  prefixOf,
} from '../../builds/java-modules.mts';
import { MANIFEST_LISTS, type ModuleReport } from '../../builds/typed/java-manifest.mts';
import { readJavaFindings } from '../../adapters/reporting/java-reports.mts';
import { mergeManifests } from '../../adapters/gradle-reports/report-modules.mts';
import type { readModuleReport } from '../../adapters/collect/module-report.mts';

const ROOT_PROJECT = ':';

function answeredReport(
  projectRoot: string,
  { path: gradlePath, directory }: Pick<AnsweredModule, 'path' | 'directory'>,
  reportDirectory: string,
): ModuleReport {
  const dir = prefixOf(projectRoot, directory);
  const { reportBase, report } = moduleReport(directory, reportDirectory);
  const lists = MANIFEST_LISTS.filter((list) => Object.hasOwn(report.manifest, list));
  return {
    key: gradlePath === ROOT_PROJECT ? 'root' : gradlePath,
    path: gradlePath,
    dir,
    reportRoot: reportBase,
    manifest: {
      ...report.manifest,
      ...Object.fromEntries(lists.map((list) => [list, prefixedRoots(report.manifest, list, dir)])),
      unrunTestSourceSets: listOf(report.manifest['unrunTestSourceSets']).map((set) => ({
        name: textOf(fieldOf(set, 'name')),
        roots: prefixedRoots(fieldsOf(set), 'roots', dir),
      })),
    },
  };
}

/** Reads the reports of a Gradle project's modules, which name their files from the checked folder. */
export function answeredReportReader(
  answered: readonly Pick<AnsweredModule, 'path' | 'directory'>[],
): typeof readModuleReport {
  return (projectRoot, moduleDirs, options) => {
    const { reportDirectory } = options;
    const modules = answered
      .filter(({ directory }) => moduleDirs.includes(directory))
      .map((module) => answeredReport(projectRoot, module, reportDirectory));
    return readJavaFindings(projectRoot, {
      ...options,
      reportBase: path.join(projectRoot, reportDirectory),
      report: { modules, manifest: mergeManifests(modules) },
      projects: mavenReportProjects(projectRoot, moduleDirs, reportDirectory),
    });
  };
}
