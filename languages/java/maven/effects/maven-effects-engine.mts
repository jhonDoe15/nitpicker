import { existsSync, realpathSync } from 'node:fs';
import path from 'node:path';
import { type JavaEnvironment, callUntyped } from '../../adapters/typed/java-values.mts';
import {
  MAVEN_REPORT_DIRECTORY,
  type Classpaths,
  type MavenModule,
} from '../typed/maven-values.mts';
import { once } from '../../../../shared/values/caching/memoized.mts';
import { fieldOf, textOf } from '../../../../shared/values/readers.mts';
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

type Analyzed = { readonly module: MavenModule; readonly classpaths: Classpaths };
type AnalyzedRun = EffectsModuleRun & { readonly compileClasspath: readonly string[] };
type BuildContext = Pick<EffectsContext, 'projectRoot' | 'environment'> & {
  readonly spawn?: unknown;
  readonly analyzed: readonly Analyzed[];
  readonly effectsOptions?: unknown;
};

function javaHomeOf(java: string, environment: JavaEnvironment): string {
  return path.isAbsolute(java) && existsSync(java)
    ? path.dirname(path.dirname(realpathSync(java)))
    : jdkHome(environment);
}

function optionsOf(effectsOptions: unknown): readonly string[] {
  return Array.isArray(effectsOptions) ? effectsOptions.map(String) : [];
}

function runsOf(context: BuildContext): AnalyzedRun[] {
  const options = optionsOf(context.effectsOptions);
  return context.analyzed.map(({ module, classpaths }) => ({
    id: module.basedir,
    lines: inputLines({
      projectRoot: context.projectRoot,
      module: { basedir: module.basedir, outputDirectory: textOf(module['outputDirectory']) },
      classpaths,
      options,
    }),
    output: outputOf(path.join(module.basedir, MAVEN_REPORT_DIRECTORY)),
    compileClasspath: classpaths.mainCompile,
  }));
}

function compiledBy(entry: string, { outputDirectory }: MavenModule): boolean {
  const output = textOf(outputDirectory);
  const packaged = entry.endsWith('.jar') && path.dirname(entry) === path.dirname(output);
  return entry === output || packaged;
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
  const choice = callUntyped(effectsJava, {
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
