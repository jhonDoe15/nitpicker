import { mkdirSync, mkdtempSync, rmSync } from 'node:fs';
import path from 'node:path';
import { runTemporaryFolder } from '../../../shared/processes/run-folder/run-folder.mts';
import { readEffectivePom } from './configuration/effective-pom.mts';
import { readReactor } from './maven-project.mts';
import { missingLauncherVersions } from './maven-tests.mts';
import { javaFormatterSettings } from '../adapters/style/java-style.mts';
import { formatTool, hostAsmTool, resolveTools } from './maven-tools.mts';
import { MAVEN_PRESETS } from '../catalog/gradle-presets.mts';
import { processorTool } from './errorprone/maven-errorprone.mts';
import { compilerOf } from './compile-sets/compiler-types.mts';
import { removeQuietly } from '../../../shared/values/cleanup/remove-quietly.mts';
import { readPinnedTools } from '../catalog/java-build.mts';
import { kotlinSetup } from './kotlin/kotlin-setup.mts';
import { staleOutputs } from './module/maven-module.mts';
import { runPrepared } from './module/prepared-run.mts';
import { mavenScope } from './reactor/maven-scope.mts';
import { reactorRootFor } from './reactor/reactor-root.mts';
import { buildOrSkipTests, testReruns } from './quick/maven-test-phase.mts';
import { type BuiltOutputs, placeBuiltOutputs } from './quick/reuse/built-outputs.mts';
import { type FailedModule, failedModules } from './reactor/failed-modules.mts';
import { type JavaEnvironment, type JavaPolicy } from '../adapters/typed/java-values.mts';
import {
  type MavenModule,
  type ToolClasspathLists,
  MAVEN_REPORT_DIRECTORY,
} from './typed/maven-values.mts';
import type {
  MavenRun,
  ToolsRequest,
  MavenPresetOptions,
  MavenPresetRun,
  Prepared,
  ReadModules,
  PrepareRequest,
} from './typed/maven-build-types.mts';
import { runnerEnvironment } from './parallel/calls/call-environment.config.mts';
import { readClasspaths } from './reactor/module-class-paths.mts';
import { withBuildSessions } from '../../../shared/engine/module/session/build-sessions.mts';

const REPORT_CLOCK_SKEW_MS = 2000;

function readModules(
  { projectRoot, mavenRoot, maven, spawn, timeoutMs }: MavenRun,
  {
    work,
    changedFiles,
  }: { readonly work: string; readonly changedFiles: readonly string[] | undefined },
): ReadModules {
  const pomRequest = { projectRoot: mavenRoot, maven, work, spawn, timeoutMs };
  const effectivePom = readEffectivePom(pomRequest);
  const reactor = readReactor(mavenRoot, effectivePom);
  const built = reactor.filter((module) => module.packaging !== 'pom');
  const scope = mavenScope({ modules: reactor, projectRoot, mavenRoot, changedFiles });
  const modules = scope.reported.filter((module) => module.packaging !== 'pom');
  if (modules.length === 0) {
    throw new Error(
      `No Maven module under ${projectRoot} builds Java classes: every module has packaging pom`,
    );
  }
  for (const file of modules.flatMap(staleOutputs)) {
    rmSync(file, { recursive: true, force: true });
  }
  for (const module of modules) {
    mkdirSync(path.join(module.basedir, MAVEN_REPORT_DIRECTORY), { recursive: true });
  }
  return { modules, reactor, built, scope, effectivePom };
}

function extraTools({ modules, policy, pinned, kotlin }: ToolsRequest): unknown[] {
  const { version } = javaFormatterSettings(policy.conventions);
  return [
    ...modules
      .map((module) => processorTool(compilerOf(module.compiler)))
      .filter((tool) => tool !== undefined),
    ...formatTool(policy.javaStyle, pinned, version),
    ...kotlin.extraTools,
    ...hostAsmTool(pinned),
  ];
}

function requireMavenPreset(preset: string | undefined): void {
  if (preset !== undefined && !MAVEN_PRESETS.includes(preset)) {
    throw new Error(
      `The ${preset} preset needs a Gradle build, and this project builds with Maven. Use the java preset for its Java sources`,
    );
  }
}

function presetTools(
  run: MavenRun & { readonly environment: JavaEnvironment | undefined },
  request: ToolsRequest,
): ToolClasspathLists {
  return resolveTools({
    ...run,
    projectRoot: run.mavenRoot,
    launcherVersions: run.quick || run.mutationOff ? [] : missingLauncherVersions(request.analyzed),
    extraTools: extraTools(request),
  });
}

function buildReactor(
  build: Parameters<typeof buildOrSkipTests>[0],
  { policy, reported }: { readonly policy: JavaPolicy; readonly reported: readonly MavenModule[] },
): { readonly timedOut: unknown[]; readonly failed: readonly FailedModule[] } {
  try {
    return { timedOut: buildOrSkipTests(build, policy), failed: [] };
  } catch (error) {
    const failed = failedModules(error, { work: build.work, modules: reported });
    if (failed === undefined) {
      throw error;
    }
    return { timedOut: [], failed };
  }
}

function builtOutputsOf(
  { projectRoot, mavenRoot, quick }: MavenRun,
  {
    live,
    reactor,
  }: { readonly live: string | undefined; readonly reactor: ReadModules['reactor'] },
): BuiltOutputs | undefined {
  if (!quick || live === undefined || live === projectRoot) {
    return undefined;
  }
  const liveMavenRoot = path.resolve(live, path.relative(projectRoot, mavenRoot));
  return placeBuiltOutputs({ checkout: mavenRoot, live: liveMavenRoot, reactor });
}

function prepare(
  run: MavenRun,
  { policy, environment, configs, work, onModules }: PrepareRequest,
): Prepared {
  const { modules, reactor, built, scope, effectivePom } = readModules(run, {
    work,
    changedFiles: policy.changedFiles,
  });
  onModules?.(modules);
  const setup = { ...run, policy, modules: built, effectivePom, work, environment };
  const kotlin = kotlinSetup(setup);
  const since = Date.now() - REPORT_CLOCK_SKEW_MS;
  const reused = builtOutputsOf(run, { live: policy.liveRoot, reactor });
  const build = { ...run, projectRoot: run.mavenRoot, selection: scope.selection, work };
  const { timedOut, failed } = buildReactor(
    { ...build, modules: built, reactor, environment, reruns: testReruns(configs), built: reused },
    { policy, reported: modules },
  );
  const failedModules = new Set(failed.map((entry) => entry.module));
  const checked = modules.filter((module) => !failedModules.has(module));
  const placed = { projectRoot: run.projectRoot, built };
  const analyzed = checked.map((module) => ({
    module,
    classpaths: readClasspaths(work, module, placed),
  }));
  const tools = presetTools(
    { ...run, environment },
    { modules: checked, analyzed, policy, pinned: run.pinned, kotlin },
  );
  const read = { reactor, built, scope, kotlin };
  return { modules: checked, ...read, since, analyzed, tools, timedOut, failed };
}

function mavenRunOf(
  projectRoot: string,
  { maven, policy = {}, spawn, timeoutMs }: MavenPresetOptions,
): MavenRun {
  const other = policy.snapshot === 'base' ? policy.policyRoot : policy.baselineRoot;
  return {
    projectRoot,
    mavenRoot: reactorRootFor(projectRoot, other),
    maven,
    spawn,
    timeoutMs,
    pinned: readPinnedTools(),
    quick: policy.quick === true,
    mutationOff: policy.mutationOff === true,
  };
}

function presetInWork(
  projectRoot: string,
  options: MavenPresetOptions,
  work: string,
): MavenPresetRun {
  const {
    policy = {},
    configs,
    environment = runnerEnvironment(),
    pitDeadline,
    onModules,
  } = options;
  const run = mavenRunOf(projectRoot, options);
  const request = { policy, environment, configs, work, onModules };
  return runPrepared(run, prepare(run, request), {
    environment,
    pitDeadline,
    configs,
    policy,
    work,
    warn: options.warn,
  });
}

export function runMavenPreset(projectRoot: string, options: MavenPresetOptions): MavenPresetRun {
  requireMavenPreset(options.policy?.preset);
  const work = mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-maven-'));
  try {
    return withBuildSessions(() => presetInWork(projectRoot, options, work));
  } finally {
    removeQuietly(work, options.warn);
  }
}
