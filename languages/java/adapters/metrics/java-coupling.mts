import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { outerClass as untypedOuterClass } from '../../ingest/class-names.mts';
import {
  buildCouplingReport,
  evaluateCoupling,
} from '../../../../shared/rules/coupling/coupling.mts';
import {
  featureRoleContract,
  PUBLIC_FACES,
} from '../../../../shared/rules/features/feature-roles.mts';
import { cycleFindings as untypedCycleFindings } from '../../guards/cycles.mts';
import { callUntyped, findingsOf, type JavaFinding } from '../typed/java-values.mts';
import type {
  CouplingEdge,
  CouplingFeatures,
  CouplingOptions,
  CouplingProject,
  CouplingReport,
  FeatureRole,
} from './java-coupling-types.mts';
import { present } from '../../../../shared/near-duplicates/tree-sitter/shape-nodes.mts';
import { underRoot } from '../../builds/paths/module-path.mts';

function cycleFindings(untyped: unknown, ...args: readonly unknown[]): JavaFinding[] {
  return findingsOf(callUntyped(untyped, ...args));
}

const outerClass: (className: string) => string = untypedOuterClass;

const COUPLING_TOOL = 'coupling';
const JDEPS_REPORT = 'jdeps.txt';
const JDEPS_CLASSES = 'jdeps-classes.txt';
const PERMITS_REPORT = 'permits.txt';
const ROOT_PACKAGE = '(root)';

export function parseJdeps(text: string): CouplingEdge[] {
  const edges: CouplingEdge[] = [];
  for (const line of text.split(/\r?\n/)) {
    const match = /^\s+(\S+)\s+->\s+(\S+)(?:\s|$)/.exec(line);
    if (match !== null) {
      edges.push({ source: present(match[1]), target: present(match[2]) });
    }
  }
  return edges;
}

function packageOf(className: string): string {
  const index = className.lastIndexOf('.');
  return index < 0 ? ROOT_PACKAGE : className.slice(0, index);
}

function featurePackage(module: string, directory: string): string {
  const name = packageOf(module);
  const qualifier = name.slice(0, name.lastIndexOf('/') + 1);
  const parts = name.slice(qualifier.length).split('.');
  const length = parts
    .map((_, index) => parts.length - index)
    .find((count) => {
      const folder = parts.slice(0, count).join('/');
      return directory === folder || directory.endsWith(`/${folder}`);
    });
  return length === undefined ? directory : `${qualifier}${parts.slice(0, length).join('.')}`;
}

function packageRoles(
  layout: unknown,
  fileOf: (className: string) => string,
): (module: string) => FeatureRole {
  const roleOfFile = featureRoleContract(layout ?? {}, PUBLIC_FACES.jvm);
  return (module) => {
    const role = roleOfFile(fileOf(module));
    return role.kind === 'feature'
      ? { ...role, directory: featurePackage(module, role.directory) }
      : role;
  };
}

export function analyzeJavaCoupling({
  classes,
  edges,
  fileOf,
  moduleOf = outerClass,
  layout,
}: CouplingOptions): CouplingReport {
  return buildCouplingReport({
    modules: [...new Set(classes.map(moduleOf))].sort(),
    edges: edges.map((edge) => ({
      source: moduleOf(edge.source),
      target: moduleOf(edge.target),
    })),
    packageOf,
    fileOf,
    roleOf: packageRoles(layout, fileOf),
  });
}

function conventionalFile(
  className: string,
  { projectRoot, sourceRoots }: { projectRoot: string; sourceRoots: readonly string[] },
): string {
  const relative = `${className.replaceAll('.', '/')}.java`;
  const candidates = sourceRoots.map((root) => underRoot(root, relative));
  return (
    candidates.find((candidate) => existsSync(path.join(projectRoot, candidate))) ??
    candidates[0] ??
    relative
  );
}

export function readCouplingFindings(
  reportRoot: string,
  { projectRoot, sourceRoots, kotlin, files, otherLanguages, layout, features }: CouplingProject,
): JavaFinding[] {
  const jdeps = path.join(reportRoot, JDEPS_REPORT);
  const classList = path.join(reportRoot, JDEPS_CLASSES);
  if (!(existsSync(jdeps) && existsSync(classList))) {
    return [];
  }
  const classes = readFileSync(classList, 'utf8').split(/\r?\n/).filter(Boolean);
  function fileOf(className: string): string {
    const known = [kotlin?.fileOf, features?.classFiles, otherLanguages, files]
      .map((fileOfClass) => fileOfClass?.get(className))
      .find((file) => file !== undefined);
    return known ?? conventionalFile(className, { projectRoot, sourceRoots });
  }
  function hasFile(className: string): boolean {
    return (
      otherLanguages?.has(className) !== true ||
      existsSync(path.join(projectRoot, fileOf(className)))
    );
  }
  const fileModules = fileRepresentatives(
    classes.map(outerClass).filter((outer) => kotlin?.moduleOf.get(outer) === undefined),
    fileOf,
  );
  function moduleOf(className: string): string {
    const outer = outerClass(className);
    return kotlin?.moduleOf.get(outer) ?? fileModules.get(outer) ?? outer;
  }
  const edges = parseJdeps(readFileSync(jdeps, 'utf8'));
  const report = analyzeJavaCoupling({ classes, edges, fileOf, moduleOf, layout });
  const withoutFile = new Set(
    classes
      .map(moduleOf)
      .filter((module) => !hasFile(module))
      .map(fileOf),
  );
  return [
    ...evaluateCoupling(report, COUPLING_TOOL),
    ...packageCycles({ reportRoot, classes, edges, moduleOf, fileOf, hasFile }, features),
  ].filter((finding) => !withoutFile.has(finding.path));
}

function fileRepresentatives(
  outers: readonly string[],
  fileOf: (className: string) => string,
): Map<string, string> {
  const byFile = new Map<string, string[]>();
  for (const outer of new Set(outers)) {
    const file = fileOf(outer);
    const names = byFile.get(file);
    if (names === undefined) {
      byFile.set(file, [outer]);
    } else {
      names.push(outer);
    }
  }
  const representatives = new Map<string, string>();
  for (const [file, names] of byFile) {
    const stem = path.basename(file, path.extname(file));
    const sorted = names.toSorted();
    const representative = present(
      sorted.find((name) => name.slice(name.lastIndexOf('.') + 1) === stem) ?? sorted[0],
    );
    for (const name of names) {
      representatives.set(name, representative);
    }
  }
  return representatives;
}

function permittedEdges(reportRoot: string): Set<string> {
  const permits = path.join(reportRoot, PERMITS_REPORT);
  return new Set(
    existsSync(permits)
      ? parseJdeps(
          readFileSync(permits, 'utf8')
            .split(/\r?\n/)
            .map((line) => `  ${line}`)
            .join('\n'),
        ).map((edge) => `${edge.source}\0${edge.target}`)
      : [],
  );
}

function packageCycles(
  {
    reportRoot,
    classes,
    edges,
    moduleOf,
    fileOf,
    hasFile,
  }: {
    readonly reportRoot: string;
    readonly classes: readonly string[];
    readonly edges: readonly CouplingEdge[];
    readonly moduleOf: (className: string) => string;
    readonly fileOf: (className: string) => string;
    readonly hasFile: (className: string) => boolean;
  },
  features: CouplingFeatures | undefined,
): JavaFinding[] {
  const permitted = permittedEdges(reportRoot);
  return cycleFindings(
    untypedCycleFindings,
    {
      modules: [...new Set(classes.map(moduleOf))],
      edges: edges
        .filter((edge) => !permitted.has(`${edge.source}\0${edge.target}`))
        .map((edge) => ({ source: moduleOf(edge.source), target: moduleOf(edge.target) })),
      packageOf,
      fileOf,
      hasFile,
    },
    COUPLING_TOOL,
    features,
  );
}
