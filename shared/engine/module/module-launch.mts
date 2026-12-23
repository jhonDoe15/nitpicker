import type { EngineEnvironment, EngineHandle, EngineLaunch, EngineLog } from '../engine-run.mts';
import { buildWideOf, MODULE_COMMANDS, type BuildWide } from './module-settings.mts';
import {
  aloneStart,
  inWaves,
  PENDING,
  togetherStart,
  type Group,
  type Held,
  type Pool,
} from './request/module-request.mts';
import { hasSessions, sessionLaunch } from './session/session-launch.mts';

function familyOf(
  argumentList: readonly string[],
): Pick<Held, 'command' | 'familyArguments'> | undefined {
  const [first = ''] = argumentList;
  if (MODULE_COMMANDS.has(first)) {
    return { command: first, familyArguments: argumentList.slice(1) };
  }
  return first.startsWith('-') ? { command: 'java', familyArguments: argumentList } : undefined;
}

function groupKey(held: Held): string {
  const settings = held.settings.toSorted(([left], [right]) => left.localeCompare(right));
  return JSON.stringify([held.options.binary, held.options.environment, settings]);
}

function defaultJdkOf(environment: EngineEnvironment): string | undefined {
  const named = environment['NITPICKER_JDK'];
  if (named !== undefined) {
    return named === '' ? undefined : named;
  }
  const home = environment['JAVA_HOME'];
  return home === '' ? undefined : home;
}

function withJdk(settings: BuildWide, environment: EngineEnvironment): BuildWide {
  const jdk = defaultJdkOf(environment);
  return jdk === undefined || settings.some(([flag]) => flag === '--jdk')
    ? settings
    : [...settings, ['--jdk', jdk]];
}

function groupsOf(pending: readonly Held[]): Group[] {
  const groups = new Map<string, Group>();
  for (const held of pending) {
    const key = groupKey(held);
    const group = groups.get(key);
    if (group === undefined) {
      groups.set(key, [held]);
    } else {
      group.push(held);
    }
  }
  return [...groups.values()];
}

function heldOf(argumentList: readonly string[], options: Held['options']): Held | undefined {
  const family = familyOf(argumentList);
  const settings = family === undefined ? undefined : buildWideOf(family.familyArguments);
  if (family === undefined || settings === undefined) {
    return undefined;
  }
  let result = PENDING;
  return {
    argumentList,
    options,
    ...family,
    settings: withJdk(settings, options.environment),
    result: () => result,
    settle: (run) => {
      result = run;
    },
  };
}

export type ModuleLaunchOptions = {
  readonly log?: EngineLog | undefined;
  /** How many engine processes run at once: requests, calls that run alone, and the calls of a request rerun alone. */
  readonly width?: number | undefined;
};

/**
 * A launch that holds each engine call until one of them is waited for, then sends every held call to one
 * `java-module` process: calls with the same binary, environment and build-wide settings become the families of
 * one request. A family the engine hands back gets the status and reason its own call would have ended with. A call
 * that cannot be a family, a group of one in a build without engine sessions, and every call of a request the engine
 * could not answer (a usage failure, no hand-back file, a process that was killed) run alone, as `launch` starts
 * them; a request that did not finish in time ends every call it holds. No more than `width` processes run at once.
 */
export function moduleLaunch(
  launch: EngineLaunch,
  { log, width = Number.POSITIVE_INFINITY }: ModuleLaunchOptions = {},
): EngineLaunch {
  const pool: Pool = { launch: sessionLaunch(launch), width, log };
  let pending: Held[] = [];
  function flush(): void {
    const taken = pending;
    pending = [];
    inWaves(
      groupsOf(taken).map((group) =>
        group.length === 1 && !hasSessions()
          ? aloneStart(group[0], launch)
          : togetherStart(group, pool),
      ),
      width,
    );
  }
  return (argumentList, options): EngineHandle => {
    const held = heldOf(argumentList, options);
    if (held === undefined) {
      return launch(argumentList, options);
    }
    pending.push(held);
    return () => {
      if (held.result() === PENDING) {
        flush();
      }
      return held.result();
    };
  };
}

/**
 * The launch of one call that nothing else is grouped with. In a build that has engine sessions, a call that can be a
 * family starts at once as a request of its own, so the session that already holds the class path answers it; any
 * other call, and every call without sessions, starts as `launch` starts it.
 */
export function buildCallLaunch(launch: EngineLaunch, log?: EngineLog): EngineLaunch {
  const pool: Pool = { launch: sessionLaunch(launch), width: 1, log };
  return (argumentList, options): EngineHandle => {
    const held = hasSessions() ? heldOf(argumentList, options) : undefined;
    if (held === undefined) {
      return launch(argumentList, options);
    }
    const finish = togetherStart([held], pool)();
    return () => {
      if (held.result() === PENDING) {
        finish();
      }
      return held.result();
    };
  };
}
