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
import { staleOutputs } from '../module/maven-module.mts';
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
  for (const file of modules.flatMap(staleOutputs)) {
    rmSync(file, { recursive: true, force: true });
  }
  for (const { basedir } of modules) {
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

function unchecked({ path: coordinates, directory, requires }: OtherProject) {
  return { coordinates, basedir: directory, packaging: 'pom', requires };
}

function prepared(
  { projectRoot }: MavenRun,
  answer: GradleAnswer,
  options: MavenPresetOptions,
): Prepared {
  const { policy = {}, environment = runnerEnvironment() } = options;
  const everything = answeredModules({ projectRoot, ...answer }, environment);
  const reactor = everything.map(({ module }) => module);
  const scope = mavenScope<ScopeModule>({
    modules: [...reactor, ...answer.others.map(unchecked)],
    projectRoot,
    mavenRoot: projectRoot,
    changedFiles: policy.changedFiles,
  });
  const modules = reactor.filter((module) => scope.reported.includes(module));
  withEmptyReports(modules);
  options.onModules?.(modules);
  return {
    modules,
    reactor,
    built: reactor,
    unread: answer.others
      .filter(({ directory }) => existsSync(path.join(directory, 'src')))
      .map(unchecked),
    scope: { ...scope, reported: modules },
    kotlin: NO_KOTLIN,
    since: Date.now(),
    analyzed: everything.filter(({ module }) => modules.includes(module)),
    tools: answer.tools,
    timedOut: [],
    failed: [],
  };
}

/** Runs the checks of every module Gradle answered for in nitpicker's own runner. Gradle has exited by then. */
export function runAnsweredPreset(
  projectRoot: string,
  { answer, ...options }: MavenPresetOptions & { readonly answer: GradleAnswer },
): MavenPresetRun {
  const { policy = {}, environment = runnerEnvironment(), configs, pitDeadline, warn } = options;
  const run: MavenRun = {
    projectRoot,
    mavenRoot: projectRoot,
    maven: undefined,
    spawn: options.spawn,
    timeoutMs: options.timeoutMs,
    pinned: readPinnedTools(),
    quick: true,
    mutationOff: true,
  };
  const work = mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-gradle-'));
  try {
    const finished = withBuildSessions(() =>
      runPrepared(run, prepared(run, answer, options), {
        ...{ environment, pitDeadline, configs, policy, work, warn },
      }),
    );
    return {
      ...finished,
      complete: finished.complete && isOneProjectBuild(projectRoot, answer.modules.length),
      unseenModules: finished.unseenModules || isPartOfLargerBuild(projectRoot),
    };
  } finally {
    removeQuietly(work, warn);
  }
}
