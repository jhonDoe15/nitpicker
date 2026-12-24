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
import { sourceFileOf, sourceLocator } from '../../source-locator/source-locator.mts';
import { declaredPackage } from '../../../../../core/diff/comparison/moved-names/declared/declared-package.mts';
import { callUntyped } from '../../typed/java-values.mts';
import { fieldOf, listOf, textOf } from '../../../../../shared/values/readers.mts';

export type Findings = readonly unknown[];
export type ModuleContext = Readonly<Record<string, unknown>> & {
  projectRoot: string;
  reportRoot: string;
  kotlin: boolean;
  quick: boolean;
};

function inProject(projectRoot: string, file: unknown): boolean {
  return firstProjectFile(projectRoot, [textOf(file)]) !== undefined;
}

function findingsIn(report: unknown): Findings {
  return listOf(fieldOf(report, 'findings'));
}

export function findingsFrom(read: unknown, ...args: readonly unknown[]): Findings {
  return listOf(callUntyped(read, ...args));
}

export function ifTested(jacoco: unknown, build: (report: unknown) => Findings): Findings {
  return jacoco === undefined ? [] : build(jacoco);
}

function jacocoFindings(context: ModuleContext, jacoco: unknown): Findings {
  return findingsIn(callUntyped(ingestJacoco, jacoco, { locate: jacocoLocator(context) }));
}

function declaredPackageReader(context: ModuleContext): (file: string) => string | undefined {
  const { projectRoot } = context;
  const textOfFile = sourceTextReader(projectRoot);
  const locate = jacocoLocator(context);
  return (file) => {
    const text = inProject(projectRoot, file) ? textOfFile(file) : undefined;
    const name = declaredPackage(text);
    if (name === undefined) {
      return undefined;
    }
    const owner = callUntyped(locate, name.replaceAll('.', '/'), path.posix.basename(file));
    return owner === file ? name : undefined;
  };
}

function crapFindings(context: ModuleContext, jacoco: unknown, crapLimit: unknown): Findings {
  const { reportRoot, projectRoot, reactorRoot } = context;
  const sources = new Map();
  const file = path.join(reportRoot, 'structure.json');
  const structure = structureEntriesOf(jsonFile(file));
  const crap = callUntyped(ingestCrap, structure, jacoco, {
    sourceRoots: context['sourceRoots'],
    packageOf: declaredPackageReader(context),
    limit: crapLimit,
    sourceText: (entry: unknown) =>
      inProject(projectRoot, fieldOf(entry, 'file'))
        ? callUntyped(javaMethodText, sources, { projectRoot, reactorRoot }, entry)
        : undefined,
  });
  return findingsIn(crap);
}

function jacocoLocator(context: ModuleContext): unknown {
  return callUntyped(sourceLocator, context.projectRoot, callUntyped(jacocoSourceRoots, context));
}

function pitFindings(context: ModuleContext): Findings {
  const { reportRoot, projectRoot } = context;
  const pitReport = path.join(reportRoot, 'pit/mutations.xml');
  if (fieldOf(context['manifest'], 'testsFailed') === true) {
    return [];
  }
  const moduleDir = fieldOf(context['module'], 'moduleDir');
  const failures = findingsFrom(pitFailureFindings, reportRoot, moduleDir);
  if (failures.length > 0 || !existsSync(pitReport)) {
    return failures;
  }
  const locate = jacocoLocator(context);
  const pit = callUntyped(ingestPit, readFileSync(pitReport, 'utf8'), {
    resolvePath: (className: unknown, sourceFile: unknown) =>
      callUntyped(sourceFileOf, locate, className, sourceFile),
    functionAt: callUntyped(functionLocator, context),
    sourceText: sourceTextReader(projectRoot),
    ...(context.kotlin ? { generated: callUntyped(kotlinGeneratedFilter, context) } : {}),
  });
  return [...findingsIn(pit), ...findingsFrom(pitSkippedFindings, reportRoot, moduleDir)];
}

export function branchFindings(context: ModuleContext, jacoco: unknown): Findings {
  const branches = callUntyped(ingestJacocoBranches, jacoco, {
    functions: callUntyped(structureFunctions, context),
    units: declarationUnits,
    locate: jacocoLocator(context),
    sourceText: sourceTextReader(context.projectRoot),
  });
  return findingsIn(branches);
}

export function coverageFindings(
  context: ModuleContext,
  {
    crapLimit,
    structureSkipped,
  }: { readonly crapLimit: unknown; readonly structureSkipped: boolean },
): Findings {
  return [
    ...ifTested(context['jacoco'], (report) => jacocoFindings(context, report)),
    ...findingsFrom(archunitFindings, context),
    ...findingsFrom(springArchFindings, context),
    ...(structureSkipped
      ? []
      : ifTested(context['jacoco'], (report) => crapFindings(context, report, crapLimit))),
    ...(context.quick || context['mutationOff'] === true ? [] : pitFindings(context)),
  ];
}
