import { existsSync, realpathSync } from 'node:fs';
import path from 'node:path';
import { type JavaEnvironment, callUntyped } from '../../adapters/typed/java-values.mts';
import {
  MAVEN_REPORT_DIRECTORY,
  type Classpaths,
  type MavenModule,
} from '../typed/maven-values.mts';
import { fieldOf, textOf } from '../../../../shared/values/readers.mts';
import { jdkHome } from '../programs/jdk-home.mts';
import {
  type EffectsJoin,
  type EffectsModuleRun,
  startEffectsOnEngine,
  writeUnavailable,
} from '../../builds/effects/effects-engine.mts';
import { type EffectsContext, effectsJava, inputLines, outputOf } from './maven-effects.mts';

type Analyzed = { readonly module: MavenModule; readonly classpaths: Classpaths };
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

function runsOf(context: BuildContext): EffectsModuleRun[] {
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
  }));
}

/**
 * Starts the effects rules of every module in one engine process, detached, before the per-module
 * checks, and returns the join that leaves each module's `effects.json` written. The engine reads
 * only the build's class folders and class paths, which the per-module checks never write, so they
 * run meanwhile. Without a JDK for the engine to read, or without the engine, each module's
 * `effects.json` says why its rules did not run.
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
  return startEffectsOnEngine(runs, {
    javaHome: javaHomeOf(java, context.environment),
    environment: context.environment,
  });
}
