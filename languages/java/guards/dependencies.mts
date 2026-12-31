import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { resolveInside } from '../../../shared/conventions/read-inside.mts';
import { parseJson, textOf } from '../../../shared/values/readers.mts';
import { usesArchive, referencedNames } from '../builds/classes/class-references.mts';
import { usageFromEngine, type DependencyUsage } from '../builds/classes/usage/engine-usage.mts';
import {
  reportOf,
  type Build,
  type DependencyFinding,
  type DependencyReport,
  type Entry,
  type ParsedReport,
} from './typed/dependency-report.mts';

const DEPENDENCIES_TOOL = 'dependencies';
const UNUSED_RULE = 'unused-declared-dependency';
const DEPENDENCIES_REPORT = 'dependencies.json';
const WIRING_ONLY = /(?:^|-)starter(?:-|$)|(?:^|-)bom$|-platform$|-dependencies$/;
const QUARKUS_GROUP = /^io\.quark(?:us|iverse)(?:\.|$)/u;
const QUARKUS_EXTENSION_FILES = [
  'META-INF/quarkus-extension.yaml',
  'META-INF/quarkus-extension.properties',
  'META-INF/quarkus-build-steps.list',
];

function isQuarkusWiring(entry: Entry, quarkusExtension: boolean): boolean {
  return quarkusExtension && QUARKUS_GROUP.test(entry.group);
}

function isUnused(entry: Entry, quarkusExtension: boolean): boolean {
  return (
    (entry.archives ?? []).length > 0 &&
    !entry.used &&
    !WIRING_ONLY.test(entry.name) &&
    !isQuarkusWiring(entry, quarkusExtension)
  );
}

const ALTERNATIVES: Readonly<Record<Build, (entry: Entry) => string>> = {
  gradle: (entry) =>
    `is declared in ${textOf(entry.configuration)} but no main class uses it. ` +
    'Remove it, declare it testImplementation if only the tests use it, ' +
    'runtimeOnly if it is only needed at run time, ' +
    'or compileOnly if only its source annotations are needed.',
  maven: () =>
    'has compile scope but no main class uses it. ' +
    'Remove it, give it test scope if only the tests use it, runtime scope if it is only needed at run time, ' +
    'or provided scope if only its source annotations are needed.',
};

function unusedFinding(
  entry: Entry,
  { buildFile, build }: { readonly buildFile: string; readonly build: Build },
): DependencyFinding {
  const id = `${entry.group}:${entry.name}`;
  return {
    tool: DEPENDENCIES_TOOL,
    rule: UNUSED_RULE,
    path: buildFile,
    identity: `unused:${id}`,
    message: `Dependency ${id} ${ALTERNATIVES[build](entry)}`,
    classification: 'enforceable',
  };
}

export function dependencyFindings(report: DependencyReport): DependencyFinding[] {
  if (!report.analyzed) {
    return [];
  }
  const build = report.build ?? 'gradle';
  const buildFile = report.buildFile ?? (build === 'maven' ? 'pom.xml' : 'build.gradle');
  const extension = report.quarkusExtension === true;
  const unused = (report.declared ?? []).filter((entry) => isUnused(entry, extension));
  const byId = new Map(unused.map((entry) => [`${entry.group}:${entry.name}`, entry]));
  return [...byId.values()].map((entry) => unusedFinding(entry, { buildFile, build }));
}

function isQuarkusExtension(classDirectories: readonly string[]): boolean {
  return classDirectories.some((directory) =>
    QUARKUS_EXTENSION_FILES.some((file) => {
      const target = resolveInside(directory, file);
      return target !== undefined && existsSync(target);
    }),
  );
}

function usedEntries(
  report: ParsedReport,
  classDirectories: readonly string[],
  known: readonly boolean[] | undefined,
): boolean[] {
  if (known?.length === report.declared.length) {
    return [...known];
  }
  const names = referencedNames(classDirectories);
  return report.declared.map((entry) =>
    entry.archivePaths.some((archive) => usesArchive(archive, names)),
  );
}

function withUsage(report: ParsedReport, known?: readonly boolean[]): DependencyReport {
  if (report.classDirectories === undefined) {
    return report;
  }
  const used = usedEntries(report, report.classDirectories, known);
  return {
    ...report,
    ...(isQuarkusExtension(report.classDirectories) ? { quarkusExtension: true } : {}),
    declared: report.declared.map((entry, index) => ({ ...entry, used: used[index] === true })),
  };
}

function dependencyReportOf(reportRoot: string): string {
  return path.join(reportRoot, DEPENDENCIES_REPORT);
}

export function dependencyUsageOf(reportRoots: readonly string[]): DependencyUsage {
  return usageFromEngine(reportRoots.map(dependencyReportOf).filter((file) => existsSync(file)));
}

export function readDependencyFindings(
  reportRoot: string,
  usage?: DependencyUsage,
): DependencyFinding[] {
  const report = dependencyReportOf(reportRoot);
  return existsSync(report)
    ? dependencyFindings(
        withUsage(reportOf(parseJson(readFileSync(report, 'utf8'))), usage?.get(report)),
      )
    : [];
}
