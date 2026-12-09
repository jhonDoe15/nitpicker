import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { engineReadsJdk, findEngine } from '../../../../shared/engine/engine-binary.mts';
import {
  runEngineSync,
  type EngineEnvironment,
  type EngineHooks,
} from '../../../../shared/engine/engine-run.mts';
import { TOOL_RUN_CEILING_MS } from '../../../../shared/processes/deadlines.mts';
import { messageOf, parseJson } from '../../../../shared/values/readers.mts';

export type EffectsModuleRun = {
  readonly id: string;
  readonly lines: readonly string[];
  readonly output: string;
};

type EngineModule = {
  readonly id: string;
  readonly main: string[];
  readonly classpath: string[];
  readonly dependency: string[];
  readonly resources: string[];
  readonly options: Record<string, string>;
  readonly output: string;
};

const LISTS = new Set(['main', 'classpath', 'dependency', 'resources']);

function engineModule({ id, lines, output }: EffectsModuleRun): EngineModule {
  const module: EngineModule = {
    id,
    main: [],
    classpath: [],
    dependency: [],
    resources: [],
    options: Object.create(null) as Record<string, string>,
    output,
  };
  for (const line of lines) {
    const space = line.indexOf(' ');
    const word = space < 0 ? '' : line.slice(0, space);
    const value = line.slice(space + 1);
    if (LISTS.has(word)) {
      module[word as 'main' | 'classpath' | 'dependency' | 'resources'].push(value);
    } else if (word === 'option') {
      const equals = value.indexOf('=');
      const key = equals < 0 ? value : value.slice(0, equals);
      module.options[key] = equals < 0 ? '' : value.slice(equals + 1);
    }
  }
  return module;
}

export function effectsRequest(modules: readonly EffectsModuleRun[]): string {
  return `${JSON.stringify({ modules: modules.map(engineModule) })}\n`;
}

function requireReports(modules: readonly EffectsModuleRun[]): void {
  for (const { output } of modules) {
    if (!existsSync(output)) {
      throw new Error(`it wrote no report to ${output}`);
    }
    parseJson(readFileSync(output, 'utf8'));
  }
}

function removeReports(modules: readonly EffectsModuleRun[]): void {
  for (const { output } of modules) {
    rmSync(output, { force: true });
  }
}

function analysed(
  modules: readonly EffectsModuleRun[],
  { binary, javaHome, environment, run }: Call,
): void {
  const work = mkdtempSync(path.join(tmpdir(), 'nitpicker-effects-engine-'));
  try {
    const request = path.join(work, 'request.json');
    writeFileSync(request, effectsRequest(modules));
    const { status, stderr } = run(['effects', request], {
      binary,
      environment: { ...environment, NITPICKER_JDK: javaHome },
    });
    if (status !== 0) {
      throw new Error(stderr.trim() || `exit status ${String(status)}`);
    }
    requireReports(modules);
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
}

type Call = {
  readonly binary: string;
  readonly javaHome: string;
  readonly environment: EngineEnvironment;
  readonly run: NonNullable<EngineHooks['run']>;
};

/**
 * Runs the effects rules of every module of a build in one engine process, each class file read
 * once, and writes each module's `effects.json` as the ASM pass would. `javaHome` is the JDK the
 * ASM pass would run on: the engine looks up the classes a module's class path lacks in it.
 * Returns false, with no report left behind, when the engine is off, has no binary for the
 * platform, cannot read that JDK's classes or fails, so the caller runs the ASM pass instead.
 */
export function effectsOnEngine(
  modules: readonly EffectsModuleRun[],
  { javaHome, environment }: { readonly javaHome: string; readonly environment: EngineEnvironment },
  {
    run = (argumentList, options) =>
      runEngineSync(argumentList, { ...options, timeoutMs: TOOL_RUN_CEILING_MS }),
    log,
  }: { readonly run?: EngineHooks['run']; readonly log?: EngineHooks['log'] | undefined } = {},
): boolean {
  removeReports(modules);
  const binary = findEngine(environment);
  if (modules.length === 0 || binary === undefined || !engineReadsJdk(javaHome)) {
    return false;
  }
  try {
    analysed(modules, { binary, javaHome, environment, run });
    return true;
  } catch (error) {
    removeReports(modules);
    log?.write(
      `nitpicker: the engine did not run the effects rules, the ASM pass runs them: ${messageOf(error)}\n`,
    );
    return false;
  }
}
