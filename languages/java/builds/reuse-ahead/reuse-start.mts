import type { JavaManifest, ModuleReport } from '../typed/java-manifest.mts';
import type { ReportProject } from '../typed/project-wide-views.mts';
import { existsSync } from 'node:fs';
import path from 'node:path';
import { readOptions } from '../../adapters/options/java-read-options.mts';
import { type JavaPolicy } from '../../adapters/typed/java-values.mts';
import { moduleReviewRoots, moduleSourceRoots } from '../../maven/manifest/maven-manifest.mts';
import { relativeRoots } from '../../maven/paths/module-paths.mts';
import { MAVEN_REPORT_DIRECTORY } from '../../maven/typed/maven-values.mts';
import type { MavenModule } from '../../maven/typed/maven-values.mts';
import { filesUnder } from '../../../../shared/filesystem.mts';
import { fieldOf, textsOf } from '../../../../shared/values/readers.mts';
import { isProjectRoot, mavenReportProjects, moduleProjectOf } from '../java-modules.mts';
import { reportModuleProjects } from '../project-wide.mts';
import {
  claimPlannedReuse,
  claimPlannedReview,
  type PlannedReview,
  startPlannedReuse,
  startPlannedReview,
} from './planned/planned-runs.mts';
import { startReuseAhead } from './reuse-ahead.mts';
import { attempt } from '../../../../shared/values/attempt/attempt.mts';
import { reusePolicy, reuseRequest, reviewPolicy, reviewRequest } from './reuse-request.mts';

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

type Parts = {
  readonly policy: JavaPolicy;
  readonly reuse: boolean;
  readonly reviewProjects?: readonly ReportProject[];
  readonly planned?: string | undefined;
};

function startFor(projectRoot: string, projects: readonly ReportProject[], parts: Parts): void {
  const { policy, reuse, reviewProjects = projects, planned } = parts;
  if (!hasManySources(projectRoot, projects)) {
    claimPlannedReuse(planned, undefined);
    claimPlannedReview(planned, undefined);
    return;
  }
  const options = readOptions(policy);
  const kotlin = options['preset'] === KOTLIN;
  if (reuse) {
    const reused = reuseRequest(projectRoot, { projects, kotlin, policy: options });
    claimPlannedReuse(planned, reused);
    startReuseAhead(reused);
  }
  const request = reviewRequest(projectRoot, { projects: reviewProjects, kotlin, policy: options });
  claimPlannedReview(planned, request);
  if (request !== undefined) {
    startReuseAhead(request);
  }
}

function plannedManifest(module: MavenModule): JavaManifest {
  return { ...moduleSourceRoots(module), published: module['published'] === true };
}

function mavenProjects(projectRoot: string, modules: readonly MavenModule[]): ReportProject[] {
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

function reviewRootsOf(module: MavenModule, kotlin: boolean): JavaManifest {
  const roots = moduleReviewRoots(module);
  const own = module['kotlin'];
  if (!kotlin || own === undefined) {
    return roots;
  }
  return {
    ...roots,
    kotlinSourceRoots: relativeRoots(module, textsOf(fieldOf(own, 'sourceRoots'))),
    kotlinTestSourceRoots: relativeRoots(module, textsOf(fieldOf(own, 'testSourceRoots'))),
  };
}

function mavenReviewProjects(
  projectRoot: string,
  modules: readonly MavenModule[],
  kotlin: boolean,
): ReportProject[] {
  const reportDirectory = MAVEN_REPORT_DIRECTORY;
  const [only] = modules;
  if (
    only !== undefined &&
    isProjectRoot(
      projectRoot,
      modules.map(({ basedir }) => basedir),
    )
  ) {
    const reportRoot = path.join(projectRoot, reportDirectory);
    const report = { key: 'root', dir: '', reportRoot, manifest: reviewRootsOf(only, kotlin) };
    return reportModuleProjects([report], 'root');
  }
  return modules.map((module) =>
    moduleProjectOf(projectRoot, module.basedir, {
      reportDirectory,
      manifest: { ...reviewRootsOf(module, kotlin), published: module['published'] },
    }),
  );
}

/**
 * Starts the reuse part and the review part when Maven has listed the modules, before it builds
 * them. The review request is the one `startMavenReview` reads back from the written manifests,
 * so the run started here is kept unless the build dropped a module.
 */
export function startMavenReuse(
  projectRoot: string,
  modules: readonly MavenModule[],
  policy: JavaPolicy = {},
): void {
  startFor(projectRoot, mavenProjects(projectRoot, modules), {
    policy,
    reuse: true,
    reviewProjects: mavenReviewProjects(
      projectRoot,
      modules,
      readOptions(policy)['preset'] === KOTLIN,
    ),
  });
}

/**
 * Starts the review and reuse parts before Gradle runs: each waits for the module plan the init
 * script writes once the task graph is ready. Undefined when the review inputs cannot go to a process.
 */
export function planGradleReview(
  projectRoot: string,
  reportBase: string,
  policy: JavaPolicy = {},
): PlannedReview | undefined {
  const options = readOptions(policy);
  const kotlin = options['preset'] === KOTLIN;
  const inputs = { projects: [], kotlin, policy: options };
  if (!hasManySources(projectRoot, [{ sourceRoots: ['.'] }])) {
    return undefined;
  }
  if (reviewRequest(projectRoot, inputs) === undefined) {
    return undefined;
  }
  const shared = { projectRoot, reportBase, kotlin };
  const planned = startPlannedReview({ ...shared, policy: reviewPolicy(options) });
  startPlannedReuse(planned, { ...shared, policy: reusePolicy(options) });
  return planned;
}

export function startGradleReuse(
  projectRoot: string,
  { modules }: { readonly modules: readonly ModuleReport[] },
  { policy = {}, planned }: { policy?: JavaPolicy | undefined; planned?: string | undefined } = {},
): void {
  const projects = reportModuleProjects(modules, 'root');
  startFor(projectRoot, projects, { policy, reuse: true, planned });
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
    startFor(projectRoot, projects.value, { policy, reuse: false });
  }
}
