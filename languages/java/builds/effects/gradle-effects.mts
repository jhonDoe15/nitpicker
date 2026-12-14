import { existsSync, readFileSync, rmSync } from 'node:fs';
import path from 'node:path';
import { type EngineEnvironment, type EngineHooks } from '../../../../shared/engine/engine-run.mts';
import { fieldOf, messageOf, parseJson, textOf } from '../../../../shared/values/readers.mts';
import { type EffectsModuleRun, effectsOnEngine, writeUnavailable } from './effects-engine.mts';

export const EFFECTS_ENGINE_REQUEST = 'effects-engine.json';

type Deferred = EffectsModuleRun & {
  readonly request: string;
  readonly input: string;
  readonly javaHome: string;
};
type Finish = {
  readonly environment: EngineEnvironment;
  readonly run?: EngineHooks['run'];
};

function deferredIn(reportRoot: string): Deferred | undefined {
  const request = path.join(reportRoot, EFFECTS_ENGINE_REQUEST);
  if (!existsSync(request)) {
    return undefined;
  }
  const parsed = parseJson(readFileSync(request, 'utf8'));
  const input = textOf(fieldOf(parsed, 'input'));
  return {
    id: reportRoot,
    request,
    input,
    lines: readFileSync(input, 'utf8')
      .split(/\r\n|\r|\n/u)
      .filter((line) => line !== ''),
    output: textOf(fieldOf(parsed, 'output')),
    javaHome: textOf(fieldOf(parsed, 'javaHome')),
  };
}

function readable(reportRoot: string): Deferred | undefined {
  try {
    return deferredIn(reportRoot);
  } catch (error) {
    rmSync(path.join(reportRoot, EFFECTS_ENGINE_REQUEST), { force: true });
    writeUnavailable(
      path.join(reportRoot, 'effects.json'),
      `its Gradle request could not be read: ${messageOf(error)}`,
    );
    return undefined;
  }
}

type JdkGroup = { readonly javaHome: string; readonly modules: readonly Deferred[] };

function byJdk(modules: readonly Deferred[]): JdkGroup[] {
  const groups = new Map<string, Deferred[]>();
  for (const module of modules) {
    const group = groups.get(module.javaHome);
    if (group) {
      group.push(module);
    } else {
      groups.set(module.javaHome, [module]);
    }
  }
  return [...groups].map(([javaHome, grouped]) => ({ javaHome, modules: grouped }));
}

/**
 * Runs the effects rules that the Gradle tasks left to one engine process for the whole build:
 * each task wrote its input lines and `effects-engine.json` in its report folder in place of
 * `effects.json`. Modules on the same JDK share one engine run; without the engine every module
 * gets an `unavailable` report (`effectsOnEngine`).
 */
export function finishGradleEffects(reportRoots: readonly string[], finish: Finish): void {
  const deferred = reportRoots.map(readable).filter((module) => module !== undefined);
  for (const { javaHome, modules } of byJdk(deferred)) {
    effectsOnEngine(modules, { javaHome, environment: finish.environment }, { run: finish.run });
  }
  for (const module of deferred) {
    rmSync(module.request, { force: true });
    rmSync(module.input, { force: true });
  }
}
