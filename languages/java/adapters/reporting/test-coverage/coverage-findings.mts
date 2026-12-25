import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { ingestCrap } from '../../../ingest/crap.mts';
import { ingestJacoco } from '../../../ingest/coverage-reports/jacoco.mts';
import { ingestPit } from '../../../ingest/pit.mts';
import { ingestJacocoBranches } from '../../../ingest/coverage-reports/jacoco-branches.mts';
import { pitFailureFindings } from '../../../builds/pit-failure/pit-failure.mts';
import { pitSkippedFindings } from '../../../builds/pit-failure/pit-skipped.mts';
import { firstProjectFile } from '../../../../../shared/conventions/read-inside.mts';
import { archunitFindings, springArchFindings } from '../archunit/archunit-findings.mts';
import { javaMethodText } from '../../metrics/java-structure.mts';
import { jsonFile } from '../../../../../shared/values/json/json-file.mts';
import { structureEntriesOf } from '../../../../../shared/function-reports/structure-report.mts';
import {
  declarationUnits,
  functionLocator,
  sourceTextReader,
  structureFunctions,
} from '../function-locator.mts';
import { jacocoSourceRoots, kotlinGeneratedFilter } from '../kotlin-reports.mts';
import {
  sourcePackage,
  sourceFileOf,
  sourceLocator,
} from '../../source-locator/source-locator.mts';
import type { JavaFinding } from '../../typed/java-values.mts';
import type { ModuleContext } from '../typed/module-context.mts';

type CoverageContext = Pick<
  ModuleContext,
  | 'projectRoot'
  | 'reportRoot'
  | 'reactorRoot'
  | 'sourceRoots'
  | 'manifest'
  | 'module'
  | 'kotlin'
  | 'quick'
  | 'jacoco'
  | 'classLimits'
  | 'featureLayout'
> &
  Partial<Pick<ModuleContext, 'mutationOff'>>;

export function ifTested(
  jacoco: string | undefined,
  build: (report: string) => readonly JavaFinding[],
): readonly JavaFinding[] {
  return jacoco === undefined ? [] : build(jacoco);
}

function jacocoFindings(context: CoverageContext, jacoco: string): JavaFinding[] {
  return ingestJacoco(jacoco, { locate: jacocoLocator(context) }).findings;
}

function declaredPackageReader(context: CoverageContext): (file: string) => string | undefined {
  const { projectRoot } = context;
  const textOfFile = sourceTextReader(projectRoot);
  const locate = jacocoLocator(context);
  return (file) => {
    const text = firstProjectFile(projectRoot, [file]) !== undefined ? textOfFile(file) : undefined;
    const name = sourcePackage(text);
    if (name === undefined) {
      return undefined;
    }
    const owner = locate(name.replaceAll('.', '/'), path.posix.basename(file));
    return owner === file ? name : undefined;
  };
}

function crapFindings(
  context: CoverageContext,
  jacoco: string,
  crapLimit: number | undefined,
): JavaFinding[] {
  const { reportRoot, projectRoot, reactorRoot } = context;
  const sources = new Map<string, string[]>();
  const file = path.join(reportRoot, 'structure.json');
  const structure = structureEntriesOf(jsonFile(file));
  return ingestCrap(structure, jacoco, {
    sourceRoots: context.sourceRoots,
    packageOf: declaredPackageReader(context),
    limit: crapLimit,
    sourceText: (entry) =>
      firstProjectFile(projectRoot, [entry.file]) === undefined
        ? undefined
        : javaMethodText(sources, { projectRoot, reactorRoot }, entry),
  }).findings;
}

function jacocoLocator(context: CoverageContext): ReturnType<typeof sourceLocator> {
  return sourceLocator(context.projectRoot, jacocoSourceRoots(context));
}

function pitFindings(context: CoverageContext): JavaFinding[] {
  const { reportRoot, projectRoot } = context;
  const pitReport = path.join(reportRoot, 'pit/mutations.xml');
  if (context.manifest['testsFailed'] === true) {
    return [];
  }
  const { moduleDir } = context.module;
  const failures = pitFailureFindings(reportRoot, moduleDir);
  if (failures.length > 0 || !existsSync(pitReport)) {
    return failures;
  }
  const locate = jacocoLocator(context);
  const pit = ingestPit(readFileSync(pitReport, 'utf8'), {
    resolvePath: (className, sourceFile) => sourceFileOf(locate, className, sourceFile),
    functionAt: functionLocator(context),
    sourceText: sourceTextReader(projectRoot),
    ...(context.kotlin ? { generated: kotlinGeneratedFilter(context) } : {}),
  });
  return [...pit.findings, ...pitSkippedFindings(reportRoot, moduleDir)];
}

export function branchFindings(context: CoverageContext, jacoco: string): JavaFinding[] {
  return ingestJacocoBranches(jacoco, {
    functions: structureFunctions(context),
    units: declarationUnits,
    locate: jacocoLocator(context),
    sourceText: sourceTextReader(context.projectRoot),
  }).findings;
}

export function coverageFindings(
  context: CoverageContext,
  {
    crapLimit,
    structureSkipped,
  }: { readonly crapLimit: number | undefined; readonly structureSkipped: boolean },
): JavaFinding[] {
  return [
    ...ifTested(context.jacoco, (report) => jacocoFindings(context, report)),
    ...archunitFindings(context),
    ...springArchFindings(context),
    ...(structureSkipped
      ? []
      : ifTested(context.jacoco, (report) => crapFindings(context, report, crapLimit))),
    ...(context.quick || context.mutationOff ? [] : pitFindings(context)),
  ];
}
