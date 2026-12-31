import path from 'node:path';
import { inModulePath, moduleReport, prefixOf } from '../../builds/java-modules.mts';
import { MANIFEST_LISTS, type ModuleReport } from '../../builds/typed/java-manifest.mts';
import { textsOf } from '../../../../shared/values/readers.mts';
import { readJavaFindings } from '../../adapters/reporting/java-reports.mts';
import { mergeManifests } from '../../adapters/gradle-reports/report-modules.mts';
import type { readModuleReport } from '../../adapters/collect/module-report.mts';

function answeredReport(
  projectRoot: string,
  moduleDir: string,
  reportDirectory: string,
): ModuleReport[] {
  const dir = prefixOf(projectRoot, moduleDir);
  return moduleReport(moduleDir, reportDirectory).report.modules.map((module) => {
    const { manifest } = module;
    const lists = MANIFEST_LISTS.filter((list) => manifest[list] !== undefined);
    return {
      ...module,
      key: dir === '' ? 'root' : dir,
      path: dir === '' ? ':' : `:${dir.replaceAll('/', ':')}`,
      dir,
      manifest: {
        ...manifest,
        ...Object.fromEntries(
          lists.map((list) => [
            list,
            textsOf(manifest[list]).map((root) => inModulePath(dir, root)),
          ]),
        ),
      },
    };
  });
}

/** Reads the reports of a Gradle project's modules, which name their files from the checked folder. */
export const readAnsweredReport: typeof readModuleReport = (projectRoot, moduleDirs, options) => {
  const { reportDirectory } = options;
  const modules = moduleDirs.flatMap((dir) => answeredReport(projectRoot, dir, reportDirectory));
  return readJavaFindings(projectRoot, {
    ...options,
    reportBase: path.join(projectRoot, reportDirectory),
    report: { modules, manifest: mergeManifests(modules) },
  });
};
