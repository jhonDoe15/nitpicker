import { existsSync, realpathSync } from 'node:fs';
import path from 'node:path';
import { type JavaEnvironment, callUntyped } from '../../adapters/typed/java-values.mts';
import type { Classpaths, MavenModule } from '../typed/maven-values.mts';
import { fieldOf, textOf } from '../../../../shared/values/readers.mts';
import { jdkHome } from '../programs/jdk-home.mts';
import { MAVEN_REPORT_DIRECTORY } from '../module/maven-module.mts';
import { type EffectsModuleRun, effectsOnEngine } from '../../builds/effects/effects-engine.mts';
import type { EngineLog } from '../../../../shared/engine/engine-run.mts';
import { type EffectsContext, effectsJava, inputLines, outputOf } from './maven-effects.mts';

type Analyzed = { readonly module: MavenModule; readonly classpaths: Classpaths };
type BuildContext = Pick<EffectsContext, 'projectRoot' | 'environment'> & {
  readonly spawn?: unknown;
  readonly analyzed: readonly Analyzed[];
  readonly effectsOptions?: unknown;
  readonly log?: EngineLog | undefined;
};

function javaHomeOf(java: string, environment: JavaEnvironment): string {
  return path.isAbsolute(java) && existsSync(java)
    ? path.dirname(path.dirname(realpathSync(java)))
    : jdkHome(environment);
}

function optionsOf(effectsOptions: unknown): readonly string[] {
  return Array.isArray(effectsOptions) ? effectsOptions.map(String) : [];
}

/**
 * Runs the effects rules of every module in one engine process before the per-module checks, and
 * returns the modules (base folders) whose `effects.json` the engine wrote; the per-module checks
 * run the ASM pass for the others.
 */
export function mavenEffectsOnEngine(context: BuildContext): ReadonlySet<string> {
  const choice = callUntyped(effectsJava, {
    spawn: context.spawn,
    environment: context.environment,
  });
  const java = fieldOf(choice, 'java');
  if (typeof java !== 'string' || context.analyzed.length === 0) {
    return new Set();
  }
  const options = optionsOf(context.effectsOptions);
  const runs: EffectsModuleRun[] = context.analyzed.map(({ module, classpaths }) => ({
    id: module.basedir,
    lines: inputLines({
      projectRoot: context.projectRoot,
      module: { basedir: module.basedir, outputDirectory: textOf(module['outputDirectory']) },
      classpaths,
      options,
    }),
    output: outputOf(path.join(module.basedir, MAVEN_REPORT_DIRECTORY)),
  }));
  const done = effectsOnEngine(
    runs,
    { javaHome: javaHomeOf(java, context.environment), environment: context.environment },
    { log: context.log },
  );
  return new Set(done ? context.analyzed.map(({ module }) => module.basedir) : []);
}
