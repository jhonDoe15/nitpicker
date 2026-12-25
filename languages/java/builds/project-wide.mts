import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import type { JavaFinding } from '../adapters/typed/java-values.mts';
import {
  copiedConstantFindings,
  copyPastedTestFindings,
  springContextFindings,
  hierarchyFindings,
  jdepsEdges,
  fixedDelayFindings,
  maxValueFindings,
  stringCallFindings,
  valueCheckFindings,
  minedFindings,
  nullableReturnFindings,
  mutatingMethodFindings,
  nullFallThroughFindings,
  selfRecursionFindings,
  roundTripFindings,
  classUsesOf,
  type Cycles,
  type CouplingRun,
  type Declared,
  type ModuleReport,
  type ProjectClasses,
  type WideRun,
  type JdeEdge,
  type KotlinNodes,
  type ReportProject,
} from './typed/project-wide-views.mts';
import { readCouplingFindings } from '../adapters/metrics/java-coupling.mts';
import { readFeatureGraph } from '../adapters/features/feature-findings.mts';
import { readJavaFileLimitFindings } from '../adapters/metrics/java-structure.mts';
import { inModule } from './paths/module-path.mts';
import { classFile, sourceLocator } from '../adapters/source-locator/source-locator.mts';
import { jointSourceRoots } from '../adapters/metrics/other-languages/joint-roots.mts';
import { readKotlinMetrics, kotlinModules } from '../adapters/kotlin/kotlin-metrics.mts';
import { outerClass, qualifiedClass as qualified } from '../ingest/class-names.mts';
import { readTestRuntimeFindings } from '../adapters/test-runtime/test-runtime-findings.mts';
import { jvmReuseAhead, reviewRulesAhead } from './reuse-ahead/reuse-ahead.mts';
import { otherLanguageFiles } from '../adapters/metrics/other-languages/other-language-files.mts';

const JDEPS_REPORT = 'jdeps.txt';
const JDEPS_CLASSES = 'jdeps-classes.txt';
const PERMITS_REPORT = 'permits.txt';

function readLines(reportRoot: string, name: string): string[] {
  return readFileSync(path.join(reportRoot, name), 'utf8').split(/\r?\n/u).filter(Boolean);
}

function declaringProjects(projects: readonly ProjectClasses[]): Map<string, string[]> {
  const declarations = projects.flatMap(({ classes, qualifier }) =>
    [...new Set(classes.map(outerClass))].map((className) => ({ className, qualifier })),
  );
  const byClass = Map.groupBy(declarations, ({ className }) => className);
  return new Map(
    [...byClass].map(([className, found]) => [className, found.map(({ qualifier }) => qualifier)]),
  );
}

function targetOf(
  target: string,
  { qualifier, declared }: { readonly qualifier: string; readonly declared: Declared },
): string | undefined {
  const owners = declared.get(outerClass(target)) ?? [];
  if (owners.includes(qualifier)) {
    return qualified(qualifier, target);
  }
  const [only] = owners;
  return owners.length === 1 && only !== undefined ? qualified(only, target) : undefined;
}

function classFiles(
  projectRoot: string,
  { classes, qualifier, sourceRoots }: ProjectClasses,
): [string, string | undefined][] {
  const roots = jointSourceRoots(projectRoot, sourceRoots);
  const locate = sourceLocator(projectRoot, roots);
  return classes
    .map(outerClass)
    .map((name) => [
      qualified(qualifier, name),
      roots.length === 0 ? undefined : classFile(name, { locate, sourceRoots: roots }),
    ]);
}

function kotlinNodes(projects: readonly ReportProject[]): KotlinNodes {
  const moduleOf = new Map<string, string>();
  const fileOf = new Map<string, string>();
  for (const project of projects) {
    const nodes = kotlinModules(readKotlinMetrics(project.reportRoot));
    for (const [className, node] of nodes.moduleOf) {
      moduleOf.set(qualified(project.qualifier, className), qualified(project.qualifier, node));
    }
    for (const [node, file] of nodes.fileOf) {
      fileOf.set(qualified(project.qualifier, node), inModule(project.filePrefix, file));
    }
  }
  return { moduleOf, fileOf };
}

function qualifiedEdges(
  project: ReportProject,
  text: string,
  declared: Declared,
): { source: string; target: string }[] {
  return jdepsEdges(text)
    .map((edge: JdeEdge) => ({
      source: qualified(project.qualifier, edge.source),
      target: targetOf(edge.target, { qualifier: project.qualifier, declared }),
    }))
    .flatMap(({ source, target }) => (target === undefined ? [] : [{ source, target }]));
}

function permitsText(reportRoot: string): string {
  const file = path.join(reportRoot, PERMITS_REPORT);
  return existsSync(file)
    ? readLines(reportRoot, PERMITS_REPORT)
        .map((line) => `  ${line}`)
        .join('\n')
    : '';
}

function mergedPermits(projects: readonly ProjectClasses[], declared: Declared): string {
  const lines = projects.flatMap((project) =>
    qualifiedEdges(project, permitsText(project.reportRoot), declared).map(
      ({ source, target }) => `${source} -> ${target}\n`,
    ),
  );
  return [...new Set(lines)].join('');
}

function mergeProjects(
  projectRoot: string,
  projects: readonly ProjectClasses[],
  mergedRoot: string,
): Map<string, string | undefined> {
  const declared = declaringProjects(projects);
  const edges = projects.flatMap((project) =>
    qualifiedEdges(
      project,
      readFileSync(path.join(project.reportRoot, JDEPS_REPORT), 'utf8'),
      declared,
    ),
  );
  mkdirSync(mergedRoot, { recursive: true });
  writeFileSync(
    path.join(mergedRoot, JDEPS_CLASSES),
    projects
      .flatMap((project) =>
        project.classes.map((name) => `${qualified(project.qualifier, name)}\n`),
      )
      .join(''),
  );
  writeFileSync(
    path.join(mergedRoot, JDEPS_REPORT),
    edges.map(({ source, target }) => `   ${source} -> ${target}\n`).join(''),
  );
  writeFileSync(path.join(mergedRoot, PERMITS_REPORT), mergedPermits(projects, declared));
  return new Map(projects.flatMap((project) => classFiles(projectRoot, project)));
}

function withClassFiles(cycles: Cycles): Cycles & { readonly classFiles: Map<string, string> } {
  const classes = cycles.classes ?? [];
  return {
    ...cycles,
    classFiles: new Map(
      classes.map(({ qualifier, name, file }): [string, string] => [
        qualified(qualifier, name),
        file,
      ]),
    ),
  };
}

function couplingFindings(
  projectRoot: string,
  { projects, mergedRoot, manifest, kotlin, layout, features }: CouplingRun,
): JavaFinding[] {
  const complete = projects
    .filter(({ reportRoot }) =>
      [JDEPS_REPORT, JDEPS_CLASSES].every((name) => existsSync(path.join(reportRoot, name))),
    )
    .map((project) => ({ ...project, classes: readLines(project.reportRoot, JDEPS_CLASSES) }));
  if (complete.length === 0) {
    return [];
  }
  const otherLanguages = otherLanguageFiles(projectRoot, complete);
  function coupling(
    reportRoot: string,
    listed: readonly ReportProject[],
    files: Map<string, string | undefined> | undefined,
  ): JavaFinding[] {
    return readCouplingFindings(reportRoot, {
      projectRoot,
      sourceRoots: manifest.sourceRoots ?? [],
      kotlin: kotlin ? kotlinNodes(listed) : undefined,
      files,
      otherLanguages,
      layout,
      features,
    });
  }
  const [single] = complete;
  if (complete.length === 1 && single?.qualifier === '') {
    return coupling(single.reportRoot, complete, undefined);
  }
  return coupling(mergedRoot, complete, mergeProjects(projectRoot, complete, mergedRoot));
}

export function reportModuleProjects(
  modules: readonly ModuleReport[],
  rootKey: string,
): ReportProject[] {
  return modules.map((module) => ({
    reportRoot: module.reportRoot,
    qualifier: module.key === rootKey ? '' : module.dir,
    sourceRoots: module.manifest.sourceRoots ?? [],
    kotlinSourceRoots: module.manifest.kotlinSourceRoots ?? [],
    testSourceRoots: module.manifest.testSourceRoots ?? [],
    kotlinTestSourceRoots: module.manifest.kotlinTestSourceRoots ?? [],
    kotlinExcludedFiles: module.manifest.kotlinExcludedFiles ?? [],
    resourceRoots: module.manifest.resourceRoots ?? [],
  }));
}

export function reviewRuleFindings(
  projectRoot: string,
  options: Pick<WideRun, 'projects' | 'kotlin' | 'policy'>,
): JavaFinding[] {
  return [
    ...roundTripFindings(projectRoot, options),
    ...copiedConstantFindings(projectRoot, options),
    ...copyPastedTestFindings(projectRoot, options),
    ...springContextFindings(projectRoot, options),
    ...maxValueFindings(projectRoot, options),
    ...stringCallFindings(projectRoot, options),
    ...valueCheckFindings(projectRoot, options),
    ...minedFindings(projectRoot, options),
    ...nullFallThroughFindings(projectRoot, options),
    ...nullableReturnFindings(projectRoot, options),
    ...selfRecursionFindings(projectRoot, options),
    ...fixedDelayFindings(projectRoot, options),
    ...mutatingMethodFindings(projectRoot, options),
    ...hierarchyFindings(projectRoot, options),
  ];
}

export function projectWideReport(
  projectRoot: string,
  { projects, mergedRoot, manifest, kotlin, policy, classUses }: WideRun,
): { findings: JavaFinding[]; imports: unknown } {
  const features = readFeatureGraph(projectRoot, {
    projects,
    kotlin,
    policy: { layout: policy.layout, exceptions: policy.exceptions },
  });
  const beforeReuse = [
    ...readJavaFileLimitFindings(projectRoot, {
      manifest,
      kotlin,
      policy: {
        thresholds: policy.fileLimits,
        conventions: policy.conventions,
        exclude: policy.exclude,
        exceptions: policy.exceptions,
        baselineRoot: policy.baselineRoot,
      },
    }),
    ...couplingFindings(projectRoot, {
      projects,
      mergedRoot,
      manifest,
      kotlin,
      layout: features.layout,
      features: withClassFiles(features.cycles),
    }),
    ...classUsesOf(projectRoot, { projects, policy, classUses }),
    ...readTestRuntimeFindings(projectRoot, { projects }),
  ];
  const review = { projects, kotlin, policy };
  const afterReuse = reviewRulesAhead(projectRoot, review, reviewRuleFindings);
  const reuse = jvmReuseAhead(projectRoot, {
    projects,
    kotlin,
    policy: { ...policy, layout: features.layout },
  });
  const findings = [...beforeReuse, ...reuse.findings, ...afterReuse, ...features.findings];
  return { findings, imports: reuse.imports };
}
