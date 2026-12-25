import { existsSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { engineEnvironment } from '../../../../shared/engine/engine-environment.config.mts';
import { type EngineEnvironment, type EngineHooks } from '../../../../shared/engine/engine-run.mts';
import { once } from '../../../../shared/values/caching/memoized.mts';
import {
  type Fields,
  fieldOf,
  fieldsOf,
  messageOf,
  optionalText,
  parseJson,
  textOf,
} from '../../../../shared/values/readers.mts';
import {
  type EffectsJoin,
  type EffectsModuleRun,
  startEffectsOnEngine,
  writeUnavailable,
} from './effects-engine.mts';
import { awaitSessionEffects, effectsSession, submitEffectsModule } from './effects-requests.mts';

export const EFFECTS_ENGINE_REQUEST = 'effects-engine.json';

type Deferred = EffectsModuleRun & {
  readonly request: string;
  readonly input: string;
  readonly javaHome: string;
  readonly session: string | undefined;
  readonly fields: Fields;
};
type Finish = {
  readonly environment: EngineEnvironment;
  readonly run?: EngineHooks['run'];
  readonly launch?: EngineHooks['launch'];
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
    session: optionalText(fieldOf(parsed, 'session')),
    fields: fieldsOf(parsed),
  };
}

export function submitGradleEffects(reportRoot: string, needed: readonly string[]): boolean {
  const module = deferredIn(reportRoot);
  if (module === undefined) {
    return false;
  }
  const folder = effectsSession({ javaHome: module.javaHome, environment: engineEnvironment() });
  if (folder === undefined) {
    return false;
  }
  submitEffectsModule(folder, { ...module, needs: needed });
  writeFileSync(module.request, `${JSON.stringify({ ...module.fields, session: folder })}\n`);
  return true;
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

function startGroup({ javaHome, modules }: JdkGroup, finish: Finish): EffectsJoin {
  const hooks = { run: finish.run, launch: finish.launch };
  function start(): EffectsJoin {
    return startEffectsOnEngine(modules, { javaHome, environment: finish.environment }, hooks);
  }
  const sent = modules.every((module) => module.session !== undefined);
  const folder = modules.find((module) => module.session !== undefined)?.session;
  if (!sent) {
    if (folder !== undefined) {
      awaitSessionEffects(
        folder,
        modules.filter((module) => module.session === folder),
      );
    }
    return start();
  }
  return once(() => {
    if (folder !== undefined && !awaitSessionEffects(folder, modules)) {
      start()();
    }
  });
}

/**
 * Starts the effects rules that the Gradle tasks left to the engine: each task wrote its input lines and
 * `effects-engine.json` in its report folder in place of `effects.json`, and sent the module to the build's engine
 * session when there is one. A JDK whose modules all reached the session only waits for it; when any of them did not,
 * or the session left a report out, the modules of that JDK run together in one engine process (without the engine
 * every module gets an `unavailable` report, `startEffectsOnEngine`). The engines run beside the caller's other work;
 * the returned join waits for them and removes the requests, and may run again.
 */
export function startGradleEffects(reportRoots: readonly string[], finish: Finish): EffectsJoin {
  const deferred = reportRoots.map(readable).filter((module) => module !== undefined);
  const joins = byJdk(deferred).map((group) => startGroup(group, finish));
  return () => {
    for (const join of joins) {
      join();
    }
    for (const module of deferred) {
      rmSync(module.request, { force: true });
      rmSync(module.input, { force: true });
    }
  };
}

/** `startGradleEffects` joined at once. */
export function finishGradleEffects(reportRoots: readonly string[], finish: Finish): void {
  startGradleEffects(reportRoots, finish)();
}
