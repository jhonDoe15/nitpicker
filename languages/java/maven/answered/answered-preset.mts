import { existsSync, mkdirSync, mkdtempSync, readdirSync, rmdirSync, rmSync } from 'node:fs';
import path from 'node:path';
import { runTemporaryFolder } from '../../../../shared/processes/run-folder/run-folder.mts';
import { withBuildSessions } from '../../../../shared/engine/module/session/build-sessions.mts';
import { removeQuietly } from '../../../../shared/values/cleanup/remove-quietly.mts';
import {
  isOneProjectBuild,
  isPartOfLargerBuild,
} from '../../catalog/discovery/settings-scripts.mts';
import type { GradleAnswer, OtherProject } from '../../builds/gradle-answer/read-answer.mts';
import { readPinnedTools } from '../../catalog/java-build.mts';
import { runPrepared } from '../module/prepared-run.mts';
import { runnerEnvironment } from '../parallel/calls/call-environment.config.mts';
import { mavenScope, type ScopeModule } from '../reactor/maven-scope.mts';
import type {
  MavenPresetOptions,
  MavenPresetRun,
  MavenRun,
  Prepared,
} from '../typed/maven-build-types.mts';
import { MAVEN_REPORT_DIRECTORY, type MavenModule } from '../typed/maven-values.mts';
import { answeredModules } from './answered-modules.mts';

const NO_KOTLIN = { options: undefined, extraTools: [] };

function withEmptyReports(modules: readonly MavenModule[]): void {
  for (const { basedir } of modules) {
    rmSync(path.join(basedir, MAVEN_REPORT_DIRECTORY), { recursive: true, force: true });
    mkdirSync(path.join(basedir, MAVEN_REPORT_DIRECTORY), { recursive: true });
  }
}

/** Removes the report folders again: a Gradle project keeps its output in `build`, not in `target`. */
export function removeAnsweredReports(projectRoot: string, modules: GradleAnswer['modules']): void {
  const directories = new Set([projectRoot, ...modules.map(({ directory }) => directory)]);
  for (const directory of directories) {
    const reports = path.join(directory, MAVEN_REPORT_DIRECTORY);
    removeQuietly(reports);
    removeIfEmpty(path.dirname(reports));
  }
}

function removeIfEmpty(directory: string): void {
  if (existsSync(directory) && readdirSync(directory).length === 0) {
    rmdirSync(directory);
  }
}

function withoutCode({ path: coordinates, directory, requires }: OtherProject): ScopeModule {
  return { coordinates, basedir: directory, packaging: 'pom', requires };
}

function prepared(
  { projectRoot }: MavenRun,
  answer: GradleAnswer,
  options: MavenPresetOptions & { readonly timedOut: readonly unknown[] },
): Prepared {
  const { policy = {}, environment = runnerEnvironment() } = options;
  const everything = answeredModules(
    { projectRoot, modules: answer.modules, run: policy.quick === true ? 'quick' : 'full' },
    environment,
  );
  const reactor = everything.map(({ module }) => module);
  const scope = mavenScope<ScopeModule>({
    modules: [...reactor, ...answer.others.map(withoutCode)],
    projectRoot,
    mavenRoot: projectRoot,
    changedFiles: policy.changedFiles,
  });
  const unaffected = new Set(
    answer.modules.filter((module) => module.change === 'unaffected').map(({ path }) => path),
  );
  const modules = reactor.filter(
    (module) => scope.reported.includes(module) && !unaffected.has(module.coordinates),
  );
  const skipped = reactor.filter((module) => !modules.includes(module));
  withEmptyReports(modules);
  options.onModules?.(modules);
  return {
    modules,
    reactor,
    built: reactor,
    scope: {
      ...scope,
      reported: modules,
      notAffected: skipped.map(({ basedir }) => path.relative(projectRoot, basedir) || '.'),
    },
    kotlin: NO_KOTLIN,
    since: 0,
    analyzed: everything.filter(({ module }) => modules.includes(module)),
    tools: answer.tools,
    timedOut: [...options.timedOut],
    failed: [],
  };
}

type AnsweredOptions = MavenPresetOptions & {
  readonly answer: GradleAnswer;
  readonly timedOut?: readonly unknown[];
};

/** Runs the checks of every module Gradle answered for in nitpicker's own runner. Gradle has exited by then. */
export function runAnsweredPreset(
  projectRoot: string,
  { answer, ...options }: AnsweredOptions,
): MavenPresetRun {
  const { policy = {}, environment = runnerEnvironment(), configs, pitDeadline, warn } = options;
  const { timedOut = [] } = options;
  const run: MavenRun = {
    projectRoot,
    mavenRoot: projectRoot,
    maven: undefined,
    spawn: options.spawn,
    timeoutMs: options.timeoutMs,
    pinned: readPinnedTools(),
    quick: policy.quick === true,
    mutationOff: policy['mutationOff'] === true,
  };
  const work = mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-gradle-'));
  try {
    const finished = withBuildSessions(() =>
      runPrepared(run, prepared(run, answer, { ...options, timedOut }), {
        ...{ environment, pitDeadline, configs, policy, work, warn },
      }),
    );
    return {
      ...finished,
      gradlePaths: Object.fromEntries(
        answer.modules.map((module) => [module.directory, module.path]),
      ),
      complete: finished.complete && isOneProjectBuild(projectRoot, answer.modules.length),
      unseenModules: finished.unseenModules || isPartOfLargerBuild(projectRoot),
    };
  } finally {
    removeQuietly(work, warn);
  }
}
