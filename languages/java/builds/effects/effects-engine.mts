import { mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { engineReadsJdk, findEngine } from '../../../../shared/engine/engine-binary.mts';
import {
  engineLaunch,
  runEngineSync,
  type EngineEnvironment,
  type EngineHooks,
  type EngineLaunch,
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

function optionOf(value: string): [string, string] {
  const equals = value.indexOf('=');
  return equals < 0 ? [value, ''] : [value.slice(0, equals), value.slice(equals + 1)];
}

function valuesOf(lines: readonly string[], word: string): string[] {
  return lines.flatMap((line) =>
    line.startsWith(`${word} `) ? [line.slice(word.length + 1)] : [],
  );
}

function engineModule({ id, lines, output }: EffectsModuleRun): EngineModule {
  return {
    id,
    main: valuesOf(lines, 'main'),
    classpath: valuesOf(lines, 'classpath'),
    dependency: valuesOf(lines, 'dependency'),
    resources: valuesOf(lines, 'resources'),
    options: Object.fromEntries(valuesOf(lines, 'option').map(optionOf)),
    output,
  };
}

export function effectsRequest(modules: readonly EffectsModuleRun[]): string {
  return `${JSON.stringify({ modules: modules.map(engineModule) })}\n`;
}

function requireReports(modules: readonly EffectsModuleRun[]): void {
  for (const { output } of modules) {
    if (statSync(output, { throwIfNoEntry: false })?.isFile() !== true) {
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

/**
 * Writes the report that the effects reader turns into the one `effects/effects-unavailable` notice.
 * `failed` marks an engine that ran and broke (it crashed, was killed or wrote no report), which the
 * reader reports as a tool error rather than a note, since every effects finding of the run is lost.
 */
export function writeUnavailable(output: string, reason: string, failed = false): void {
  rmSync(output, { force: true });
  const unavailable = `The effects rules did not run: ${reason}`;
  writeFileSync(output, `${JSON.stringify(failed ? { unavailable, failed } : { unavailable })}\n`);
}

function notRun(modules: readonly EffectsModuleRun[], reason: string, failed = false): void {
  for (const { output } of modules) {
    writeUnavailable(output, reason, failed);
  }
}

const NO_ENGINE =
  'they run on the nitpicker engine, and it is off (NITPICKER_ENGINE=off) or has no binary for this platform';

/** Waits for an effects run started earlier and leaves every module's `effects.json` written. */
export type EffectsJoin = () => void;
/** `launch` replaces how the engine starts (tests); `run` makes the start block until it ends. */
type LaunchHooks = {
  readonly run?: EngineHooks['run'] | undefined;
  readonly launch?: EngineHooks['launch'] | undefined;
};

type Call = {
  readonly binary: string;
  readonly javaHome: string;
  readonly environment: EngineEnvironment;
  readonly launch: EngineLaunch;
};

function once(join: EffectsJoin): EffectsJoin {
  let joined = false;
  return () => {
    if (!joined) {
      joined = true;
      join();
    }
  };
}

function launched(modules: readonly EffectsModuleRun[], call: Call): EffectsJoin {
  const { binary, javaHome, environment, launch } = call;
  const work = mkdtempSync(path.join(tmpdir(), 'nitpicker-effects-engine-'));
  function failed(error: unknown): void {
    notRun(modules, `the engine failed: ${messageOf(error)}`, true);
  }
  function removeWork(): void {
    rmSync(work, { recursive: true, force: true });
  }
  try {
    const request = path.join(work, 'request.json');
    writeFileSync(request, effectsRequest(modules));
    const handle = launch(['effects', request, '--jdk', javaHome], { binary, environment });
    return () => {
      try {
        const { status, stderr } = handle();
        if (status !== 0) {
          throw new Error(stderr.trim() || `exit status ${String(status)}`);
        }
        requireReports(modules);
      } catch (error) {
        failed(error);
      } finally {
        removeWork();
      }
    };
  } catch (error) {
    removeWork();
    failed(error);
    return () => undefined;
  }
}

/**
 * Starts the effects rules of every module of a build in one engine process, each class file read
 * once, and returns the join that leaves each module's `effects.json` written. The engine runs
 * detached under the tool ceiling unless `hooks` makes it block (`engineLaunch`), so a caller can
 * do other work and join only where it reads the reports; the join waits once and is idempotent.
 * `javaHome` is the JDK whose classes the engine looks up when a module's class path lacks them.
 * When the engine is off, has no binary for the platform, cannot read that JDK's classes or fails,
 * every module gets an `unavailable` report saying why, so the rules show as not run rather than
 * silently passing. The engine writes only those reports.
 */
export function startEffectsOnEngine(
  modules: readonly EffectsModuleRun[],
  { javaHome, environment }: { readonly javaHome: string; readonly environment: EngineEnvironment },
  hooks: LaunchHooks = {},
): EffectsJoin {
  removeReports(modules);
  if (modules.length === 0) {
    return () => undefined;
  }
  const binary = findEngine(environment);
  if (binary === undefined) {
    notRun(modules, NO_ENGINE);
    return () => undefined;
  }
  if (!engineReadsJdk(javaHome)) {
    notRun(modules, `the engine cannot read the classes of the JDK at ${javaHome}`);
    return () => undefined;
  }
  const launch =
    hooks.launch ?? engineLaunch(hooks.run === undefined ? {} : { run: hooks.run }, 'detached');
  return once(launched(modules, { binary, javaHome, environment, launch }));
}

/** `startEffectsOnEngine` run to its end before it returns, for a caller with nothing to overlap. */
export function effectsOnEngine(
  modules: readonly EffectsModuleRun[],
  context: { readonly javaHome: string; readonly environment: EngineEnvironment },
  {
    run = (argumentList, options) =>
      runEngineSync(argumentList, { ...options, timeoutMs: TOOL_RUN_CEILING_MS }),
  }: { readonly run?: EngineHooks['run'] | undefined } = {},
): void {
  startEffectsOnEngine(modules, context, { run })();
}
