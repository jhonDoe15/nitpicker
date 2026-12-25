import {
  inModulePath,
  isProjectRoot,
  mavenReportProjects,
  mergedRoots,
  moduleReport,
  prefixOf,
} from '../../builds/java-modules.mts';
import path from 'node:path';
import { lazyStartupFacts, readJavaFindings } from '../reporting/java-reports.mts';
import { withoutRefutedFormat } from '../reporting/format-findings.mts';
import { readProjectDuplicateFindings } from '../kotlin/kotlin-duplicates.mts';
import { retargetSentence } from '../../../../shared/messages/exception-sentence.mts';
import { projectWideReport } from '../../builds/project-wide.mts';
import {
  fieldOf,
  fieldsOf,
  textsOf,
  textOf,
  optionalText,
} from '../../../../shared/values/readers.mts';
import { type JavaFinding, callUntyped, findingsOf } from '../typed/java-values.mts';

type ModuleFindings = { readonly findings: JavaFinding[]; readonly imports: unknown };

type ReportOptions = Readonly<Record<string, unknown>> & { readonly reportDirectory: string };

export function prefixedFinding(finding: JavaFinding, prefix: string): JavaFinding {
  const findingPath = inModulePath(prefix, finding.path);
  function retarget(text: string | undefined): string | undefined {
    return text === undefined ? text : textOf(retargetSentence(text, finding.path, findingPath));
  }
  const { ratchet } = finding;
  return {
    ...finding,
    path: findingPath,
    message: retarget(finding.message),
    ...(ratchet === undefined
      ? {}
      : {
          ratchet: {
            ...fieldsOf(ratchet),
            heldMessage: retarget(optionalText(fieldOf(ratchet, 'heldMessage'))),
            worseMessage: retarget(optionalText(fieldOf(ratchet, 'worseMessage'))),
          },
        }),
  };
}

function readModule(moduleDir: string, options: ReportOptions): ModuleFindings {
  const read = readJavaFindings(moduleDir, {
    ...options,
    requireKotlin: false,
    ...moduleReport(moduleDir, options.reportDirectory),
  });
  return { findings: findingsOf(fieldOf(read, 'findings')), imports: fieldOf(read, 'imports') };
}

export function readModuleFindings(
  projectRoot: string,
  moduleDirs: readonly string[],
  options: ReportOptions,
): JavaFinding[] {
  return readModuleReport(projectRoot, moduleDirs, options).findings;
}

function withReactorFormat(
  findings: readonly JavaFinding[],
  moduleDirs: readonly string[],
  options: ReportOptions,
): JavaFinding[] {
  const modules = moduleDirs.map((dir) => ({
    reportRoot: path.join(dir, options.reportDirectory),
  }));
  return findingsOf(withoutRefutedFormat([() => findings], { modules, options }));
}

function joinDuplicates({ awaitDuplicates }: ReportOptions): void {
  if (typeof awaitDuplicates === 'function') {
    callUntyped(awaitDuplicates);
  }
}

export function readModuleReport(
  projectRoot: string,
  moduleDirs: readonly string[],
  options: ReportOptions,
): ModuleFindings {
  if (isProjectRoot(projectRoot, moduleDirs)) {
    return readModule(projectRoot, { ...options, modulePath: '' });
  }
  const merged = mergedRoots(projectRoot, moduleDirs, options.reportDirectory);
  const sourceRoots = [...textsOf(merged['sourceRoots']), ...textsOf(merged['kotlinSourceRoots'])];
  const startupFacts =
    options['completeBuild'] === true
      ? lazyStartupFacts({ projectRoot, sourceRoots: [...new Set(sourceRoots)] })
      : undefined;
  const moduleFindings = moduleDirs.flatMap((moduleDir) => {
    const prefix = prefixOf(projectRoot, moduleDir);
    return readModule(moduleDir, {
      ...options,
      projectWide: false,
      reactorFormat: true,
      modulePath: prefix,
      reactorRoot: projectRoot,
      startupFacts,
    }).findings.map((finding) => prefixedFinding(finding, prefix));
  });
  const wide: unknown = callUntyped(projectWideReport, projectRoot, {
    projects: mavenReportProjects(projectRoot, moduleDirs, options.reportDirectory),
    mergedRoot: path.join(projectRoot, options.reportDirectory),
    manifest: merged,
    kotlin: options['preset'] === 'kotlin',
    policy: options,
    classUses: options['classUses'],
  });
  joinDuplicates(options);
  const duplicates = callUntyped(
    readProjectDuplicateFindings,
    path.join(projectRoot, options.reportDirectory),
    { preset: options['preset'], projectRoot },
  );
  return {
    findings: [
      ...withReactorFormat(moduleFindings, moduleDirs, options),
      ...findingsOf(duplicates),
      ...findingsOf(fieldOf(wide, 'findings')),
    ],
    imports: fieldOf(wide, 'imports'),
  };
}
