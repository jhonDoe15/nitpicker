import { spawnSync } from 'node:child_process';
import { existsSync, statSync } from 'node:fs';
import path from 'node:path';
import type { JavaEnvironment, JavaSpawn } from '../../adapters/typed/java-values.mts';
import type { Classpaths } from '../typed/maven-values.mts';
import { mainClassFolders, type WithAnsweredSets } from '../compile-sets/answered-sets.mts';
import { minimumJava } from '../jdk/maven-jdk.mts';
import { moduleEffectsOptions } from '../../adapters/effects/effects-options.mts';

type EffectsModule = WithAnsweredSets & {
  readonly basedir: string;
  readonly outputDirectory: string;
};
export type EffectsContext = {
  readonly module: EffectsModule;
  readonly classpaths: Classpaths;
  readonly projectRoot?: string | undefined;
  readonly spawn?: JavaSpawn | undefined;
  readonly environment: JavaEnvironment;
};
const NAME = 'effects';
const EFFECTS_TOOL = 'The effects engine';
const EFFECTS_JDK = 17;

function insideBuild(
  entry: string,
  {
    module,
    projectRoot,
    main,
  }: Pick<EffectsContext, 'module' | 'projectRoot'> & { readonly main: readonly string[] },
): boolean {
  const root = path.resolve(projectRoot ?? module.basedir);
  const resolved = path.resolve(entry);
  return (
    resolved.startsWith(`${root}${path.sep}`) &&
    !main.some((folder) => resolved === path.resolve(folder)) &&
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
  const main = mainClassFolders(module);
  return [
    ...main.filter((entry) => existsSync(entry)).map((entry) => `main ${entry}`),
    ...classpaths.mainCompile
      .filter((entry) => existsSync(entry))
      .map((entry) => `classpath ${entry}`),
    ...classpaths.mainCompile
      .filter((entry) => existsSync(entry) && insideBuild(entry, { module, projectRoot, main }))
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
