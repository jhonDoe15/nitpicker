import { spawnSync } from 'node:child_process';
import { existsSync, rmSync, statSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import type { JavaEnvironment, JavaSpawn } from '../../adapters/typed/java-values.mts';
import { type ToolClasspaths, resolvedTool } from '../typed/kotlin-types.mts';
import type { Classpaths } from '../typed/maven-values.mts';
import { minimumJava } from '../errorprone/maven-jdk.mts';
import { moduleEffectsOptions as untypedModuleEffectsOptions } from '../../adapters/effects/effects-options.mts';
import { EFFECTS_RELEASE, EFFECTS_TOOL, runAsmPass } from '../../builds/effects/asm-pass.mts';

type EffectsModule = { readonly basedir: string; readonly outputDirectory: string };
export type EffectsContext = {
  readonly module: EffectsModule;
  readonly reportDir: string;
  readonly tools: ToolClasspaths;
  readonly pinned: { readonly asm: string };
  readonly classpaths: Classpaths;
  readonly projectRoot?: string | undefined;
  readonly options?: readonly string[] | undefined;
  readonly spawn?: JavaSpawn | undefined;
  readonly timeoutMs?: number | undefined;
  readonly environment: JavaEnvironment;
};

const moduleEffectsOptions: (options: readonly string[], moduleDir: string) => string[] =
  untypedModuleEffectsOptions;
const NAME = 'effects';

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

function librariesOf(tools: ToolClasspaths): string[] {
  return resolvedTool(tools, 'effects').filter((entry) => existsSync(entry));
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
    minimum: EFFECTS_RELEASE,
    spawn: spawn ?? spawnSync,
    environment,
  });
}

export function outputOf(reportDir: string): string {
  return path.join(reportDir, `${NAME}.json`);
}

export function runEffects(context: EffectsContext): void {
  const { module, reportDir, tools, spawn, timeoutMs, environment } = context;
  const output = outputOf(reportDir);
  rmSync(output, { force: true });
  const { java, problem } = effectsJava(context);
  if (problem !== undefined) {
    writeFileSync(
      output,
      `${JSON.stringify({ unavailable: `${problem}; its rules did not run` })}\n`,
    );
    return;
  }
  runAsmPass({
    lines: inputLines({ ...context, options: context.options ?? [] }),
    output,
    java,
    libraries: librariesOf(tools),
    asm: context.pinned.asm,
    cwd: module.basedir,
    spawn,
    timeoutMs,
    environment,
  });
}
