import { existsSync } from 'node:fs';
import path from 'node:path';
import { readOptions } from '../../adapters/options/java-read-options.mts';
import { callUntyped, type JavaPolicy } from '../../adapters/typed/java-values.mts';
import { moduleSourceRoots } from '../../maven/manifest/maven-manifest.mts';
import { MAVEN_REPORT_DIRECTORY } from '../../maven/typed/maven-values.mts';
import type { MavenModule } from '../../maven/typed/maven-values.mts';
import { filesUnder } from '../../../../shared/filesystem.mts';
import { fieldOf, listOf, textsOf } from '../../../../shared/values/readers.mts';
import { isProjectRoot, mavenReportProjects, moduleProjectOf } from '../java-modules.mts';
import { reportModuleProjects } from '../project-wide.mts';
import { startReuseAhead } from './reuse-ahead.mts';
import { attempt } from '../../../../shared/values/attempt/attempt.mts';
import { reuseRequest, reviewRequest } from './reuse-request.mts';

const KOTLIN = 'kotlin';
const JVM_SOURCE = /\.(?:java|kts?)$/u;
const AHEAD_SOURCE_FILES = 50;

function sourceRootsOf(projectRoot: string, project: unknown): string[] {
  return [
    ...textsOf(fieldOf(project, 'sourceRoots')),
    ...textsOf(fieldOf(project, 'kotlinSourceRoots')),
  ]
    .map((root) => path.resolve(projectRoot, root))
    .filter((folder) => existsSync(folder));
}

function* sourcesUnder(root: string): Generator<string> {
  for (const file of filesUnder(root)) {
    if (JVM_SOURCE.test(file)) {
      yield file;
    }
  }
}

function* jvmSources(projectRoot: string, projects: readonly unknown[]): Generator<string> {
  for (const project of projects) {
    for (const root of sourceRootsOf(projectRoot, project)) {
      yield* sourcesUnder(root);
    }
  }
}

export function hasManySources(
  projectRoot: string,
  projects: readonly unknown[],
  enough: number = AHEAD_SOURCE_FILES,
): boolean {
  const sources = jvmSources(projectRoot, projects);
  return Array.from({ length: enough }, () => sources.next()).every((step) => step.done !== true);
}

type Parts = { readonly policy: JavaPolicy; readonly reuse: boolean; readonly review: boolean };

function startFor(
  projectRoot: string,
  projects: readonly unknown[],
  { policy, reuse, review }: Parts,
): void {
  if (!hasManySources(projectRoot, projects)) {
    return;
  }
  const options = readOptions(policy);
  const inputs = { projects, kotlin: options['preset'] === KOTLIN, policy: options };
  if (reuse) {
    startReuseAhead(reuseRequest(projectRoot, inputs));
  }
  const request = review ? reviewRequest(projectRoot, inputs) : undefined;
  if (request !== undefined) {
    startReuseAhead(request);
  }
}

function plannedManifest(module: MavenModule): Readonly<Record<string, unknown>> {
  return { ...moduleSourceRoots(module), published: module['published'] === true };
}

function mavenProjects(projectRoot: string, modules: readonly MavenModule[]): unknown[] {
  const reportDirectory = MAVEN_REPORT_DIRECTORY;
  if (
    isProjectRoot(
      projectRoot,
      modules.map(({ basedir }) => basedir),
    )
  ) {
    return modules.flatMap((module) => {
      const manifest = plannedManifest(module);
      const reportRoot = path.join(projectRoot, reportDirectory);
      const report = { key: 'root', dir: '', reportRoot, manifest };
      return reportModuleProjects([report], 'root').map((project) => ({
        ...project,
        published: manifest['published'],
      }));
    });
  }
  return modules.map((module) =>
    moduleProjectOf(projectRoot, module.basedir, {
      reportDirectory,
      manifest: plannedManifest(module),
    }),
  );
}

export function startMavenReuse(
  projectRoot: string,
  modules: readonly MavenModule[],
  policy: JavaPolicy = {},
): void {
  startFor(projectRoot, mavenProjects(projectRoot, modules), {
    policy,
    reuse: true,
    review: false,
  });
}

export function startGradleReuse(
  projectRoot: string,
  report: unknown,
  policy: JavaPolicy = {},
): void {
  const modules = listOf(fieldOf(report, 'modules'));
  const projects = listOf(callUntyped(reportModuleProjects, modules, 'root'));
  startFor(projectRoot, projects, { policy, reuse: true, review: true });
}

export function startMavenReview(
  projectRoot: string,
  moduleDirs: readonly string[],
  policy: JavaPolicy = {},
): void {
  const projects = attempt(() =>
    mavenReportProjects(projectRoot, moduleDirs, MAVEN_REPORT_DIRECTORY),
  );
  if (projects.ok) {
    startFor(projectRoot, projects.value, { policy, reuse: false, review: true });
  }
}
