import { spawnSync } from 'node:child_process';
import { existsSync, statSync } from 'node:fs';
import path from 'node:path';
import type { JavaEnvironment, JavaSpawn } from '../../adapters/typed/java-values.mts';
import type { Classpaths } from '../typed/maven-values.mts';
import { minimumJava } from '../errorprone/maven-jdk.mts';
import { moduleEffectsOptions as untypedModuleEffectsOptions } from '../../adapters/effects/effects-options.mts';

type EffectsModule = { readonly basedir: string; readonly outputDirectory: string };
export type EffectsContext = {
  readonly module: EffectsModule;
  readonly classpaths: Classpaths;
  readonly projectRoot?: string | undefined;
  readonly spawn?: JavaSpawn | undefined;
  readonly environment: JavaEnvironment;
};

const moduleEffectsOptions: (options: readonly string[], moduleDir: string) => string[] =
  untypedModuleEffectsOptions;
const NAME = 'effects';
const EFFECTS_TOOL = 'The effects engine';
/** The JDK whose classes the engine reads where a module's class path lacks them. */
const EFFECTS_JDK = 17;

function insideBuild(
  entry: string,
  { module, projectRoot }: Pick<EffectsContext, 'module' | 'projectRoot'>,
): boolean {
  const root = path.resolve(projectRoot ?? module.basedir);
  const resolved = path.resolve(entry);
  return (
    resolved.startsWith(`${root}${path.sep}`) &&
    resolved !== path.resolve(module.outputDirectory) &&
    (statSync(resolved).isDirectory() || resolved.endsWith('.jar'))
  );
}

export function inputLines({
  module,
  classpaths,
  options,
  projectRoot,
}: Pick<EffectsContext, 'module' | 'classpaths' | 'projectRoot'> & {
  readonly options: readonly string[];
}): string[] {
  return [
    ...[module.outputDirectory]
      .filter((entry) => existsSync(entry))
      .map((entry) => `main ${entry}`),
    ...classpaths.mainCompile
      .filter((entry) => existsSync(entry))
      .map((entry) => `classpath ${entry}`),
    ...classpaths.mainCompile
      .filter((entry) => existsSync(entry) && insideBuild(entry, { module, projectRoot }))
      .map((entry) => `dependency ${entry}`),
    ...moduleEffectsOptions(options, module.basedir).map((option) => `option ${option}`),
  ];
}

export function effectsJava({
  spawn,
  environment,
}: Pick<EffectsContext, 'spawn' | 'environment'>): ReturnType<typeof minimumJava> {
  return minimumJava({
    tool: EFFECTS_TOOL,
    minimum: EFFECTS_JDK,
    spawn: spawn ?? spawnSync,
    environment,
  });
}

export function outputOf(reportDir: string): string {
  return path.join(reportDir, `${NAME}.json`);
}
