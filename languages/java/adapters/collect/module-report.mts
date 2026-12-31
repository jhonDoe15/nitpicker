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
import { withoutRefutedFormat } from '../reporting/skips/refuted-formatter.mts';
import { readProjectDuplicateFindings } from '../kotlin/kotlin-duplicates.mts';
import { retargetSentence } from '../../../../shared/messages/exception-sentence.mts';
import { projectWideReport } from '../../builds/project-wide.mts';
import {
  fieldOf,
  fieldsOf,
  textOf,
  textsOf,
  optionalText,
} from '../../../../shared/values/readers.mts';
import { coveredByCpd } from '../../guards/cpd-duplicates.mts';
import { joinedPart } from './after-build/joined-part.mts';
import type { ReportPolicy } from '../reporting/typed/module-context.mts';
import type { JavaFinding } from '../typed/java-values.mts';

type ModuleFindings = { readonly findings: JavaFinding[]; readonly imports: unknown };

type ReportOptions = ReportPolicy & {
  readonly reportDirectory: string;
  /** The Gradle project path of each module folder, when Gradle answered for the modules. */
  readonly gradlePaths?: Readonly<Record<string, string>> | undefined;
};

/** A finding about a whole module, named as the Gradle tasks name it: by its project path, not its folder. */
function inModule(
  finding: JavaFinding,
  prefix: string,
  gradlePath: string | undefined,
): JavaFinding {
  if (gradlePath === undefined || finding.path !== '.') {
    return prefixedFinding(finding, prefix);
  }
  return gradlePath === ':'
    ? finding
    : { ...finding, identity: `${textOf(finding.identity)}@${gradlePath}` };
}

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
  return readJavaFindings(moduleDir, {
    ...options,
    requireKotlin: false,
    ...moduleReport(moduleDir, options.reportDirectory),
  });
}

function reportRootsOf(
  moduleDirs: readonly string[],
  { reportDirectory }: ReportOptions,
): { readonly reportRoot: string }[] {
  return moduleDirs.map((dir) => ({ reportRoot: path.join(dir, reportDirectory) }));
}

function withReactorFormat(
  findings: readonly JavaFinding[],
  moduleDirs: readonly string[],
  options: ReportOptions,
): JavaFinding[] {
  const modules = reportRootsOf(moduleDirs, options);
  return withoutRefutedFormat([() => findings], { modules, options });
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
  const sourceRoots = [...textsOf(merged.sourceRoots), ...textsOf(merged.kotlinSourceRoots)];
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
    }).findings.map((finding) => inModule(finding, prefix, options.gradlePaths?.[moduleDir]));
  });
  const wide = projectWideReport(projectRoot, {
    projects: mavenReportProjects(projectRoot, moduleDirs, options.reportDirectory),
    mergedRoot: path.join(projectRoot, options.reportDirectory),
    manifest: merged,
    kotlin: options.preset === 'kotlin',
    policy: options,
    classUses: options.classUses,
  });
  joinedPart(options, 'awaitDuplicates');
  const duplicates = readProjectDuplicateFindings(path.join(projectRoot, options.reportDirectory), {
    preset: options.preset ?? 'java',
    projectRoot,
    skip: coveredByCpd(reportRootsOf(moduleDirs, options), projectRoot),
  });
  return {
    findings: [
      ...withReactorFormat(moduleFindings, moduleDirs, options),
      ...duplicates,
      ...wide.findings,
    ],
    imports: wide.imports,
  };
}
