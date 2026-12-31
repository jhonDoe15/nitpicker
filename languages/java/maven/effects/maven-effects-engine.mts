import { existsSync, realpathSync } from 'node:fs';
import path from 'node:path';
import { type JavaEnvironment, type JavaSpawn } from '../../adapters/typed/java-values.mts';
import {
  MAVEN_REPORT_DIRECTORY,
  type Classpaths,
  type MavenModule,
} from '../typed/maven-values.mts';
import { isInsideDirectory } from '../../../../shared/paths/contained-path.mts';
import { once } from '../../../../shared/values/caching/memoized.mts';
import { fieldOf, textOf } from '../../../../shared/values/readers.mts';
import { mainSet } from '../compile-sets/answered-sets.mts';
import { jdkHome } from '../programs/jdk-home.mts';
import {
  type EffectsJoin,
  type EffectsModuleRun,
  startEffectsOnEngine,
  writeUnavailable,
} from '../../builds/effects/effects-engine.mts';
import {
  awaitSessionEffects,
  effectsSession,
  submitEffectsModule,
} from '../../builds/effects/effects-requests.mts';
import { type EffectsContext, effectsJava, inputLines, outputOf } from './maven-effects.mts';

type EffectsModule = Pick<MavenModule, 'basedir' | 'outputDirectory'> &
  Partial<Pick<MavenModule, 'answered' | 'buildDirectory'>>;
type Analyzed = { readonly module: EffectsModule; readonly classpaths: Classpaths };
type AnalyzedRun = EffectsModuleRun & { readonly compileClasspath: readonly string[] };
type BuildContext = Pick<EffectsContext, 'projectRoot' | 'environment'> & {
  readonly spawn?: JavaSpawn | undefined;
  readonly analyzed: readonly Analyzed[];
  readonly effectsOptions?: readonly string[] | undefined;
};

function javaHomeOf(java: string, environment: JavaEnvironment): string {
  return path.isAbsolute(java) && existsSync(java)
    ? path.dirname(path.dirname(realpathSync(java)))
    : jdkHome(environment);
}

function runsOf(context: BuildContext): AnalyzedRun[] {
  const options = context.effectsOptions ?? [];
  return context.analyzed.map(({ module, classpaths }) => ({
    id: module.basedir,
    lines: inputLines({
      projectRoot: context.projectRoot,
      module: module,
      classpaths,
      options,
    }),
    output: outputOf(path.join(module.basedir, MAVEN_REPORT_DIRECTORY)),
    compileClasspath: classpaths.mainCompile,
  }));
}

export function compiledBy(entry: string, module: EffectsModule): boolean {
  const { answered, outputDirectory, buildDirectory } = module;
  const packaged =
    entry.endsWith('.jar') &&
    (answered === undefined || buildDirectory === undefined
      ? path.dirname(entry) === path.dirname(outputDirectory)
      : isInsideDirectory(buildDirectory, entry));
  const folders = mainSet(module)?.classFolders ?? [outputDirectory];
  return folders.includes(entry) || packaged;
}

function neededBy(classpath: readonly string[], context: BuildContext, self: string): string[] {
  return context.analyzed
    .map(({ module }) => module)
    .filter((module) => module.basedir !== self)
    .filter((module) => classpath.some((entry) => compiledBy(entry, module)))
    .map((module) => module.basedir);
}

function sentToSession(
  context: BuildContext,
  runs: readonly AnalyzedRun[],
  javaHome: string,
): string | undefined {
  const folder = effectsSession({ javaHome, environment: context.environment });
  if (folder !== undefined) {
    for (const run of runs) {
      const needs = neededBy(run.compileClasspath, context, run.id);
      submitEffectsModule(folder, { ...run, needs });
    }
  }
  return folder;
}

/**
 * Starts the effects rules of every module in the build's engine session, or without one in one engine process,
 * detached, before the per-module checks, and returns the join that leaves each module's `effects.json` written.
 * The engine reads only the build's class folders and class paths, which the per-module checks never write, so
 * they run meanwhile. Without a JDK for the engine to read, or without the engine, each module's `effects.json`
 * says why its rules did not run.
 */
export function startMavenEffects(context: BuildContext): EffectsJoin {
  const runs = runsOf(context);
  const choice = effectsJava({
    spawn: context.spawn,
    environment: context.environment,
  });
  const java = fieldOf(choice, 'java');
  if (typeof java !== 'string') {
    for (const { output } of runs) {
      writeUnavailable(output, textOf(fieldOf(choice, 'problem')));
    }
    return () => undefined;
  }
  const javaHome = javaHomeOf(java, context.environment);
  function start(): EffectsJoin {
    return startEffectsOnEngine(runs, { javaHome, environment: context.environment });
  }
  const session = sentToSession(context, runs, javaHome);
  if (session === undefined) {
    return start();
  }
  return once(() => {
    if (!awaitSessionEffects(session, runs)) {
      start()();
    }
  });
}
