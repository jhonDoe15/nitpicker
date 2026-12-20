import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import {
  NOT_FINISHED,
  type EngineEnvironment,
  type EngineHandle,
  type EngineLaunch,
  type EngineLog,
  type EngineRun,
} from '../engine-run.mts';
import { fieldOf, listOf, messageOf, numberOr, parseJson, textOf } from '../../values/readers.mts';
import {
  buildWideArguments,
  buildWideOf,
  MODULE_COMMANDS,
  type BuildWide,
} from './module-settings.mts';
import { sessionLaunch } from './session/session-launch.mts';

type Held = {
  readonly argumentList: readonly string[];
  readonly options: { readonly binary: string; readonly environment: EngineEnvironment };
  readonly command: string;
  readonly familyArguments: readonly string[];
  readonly settings: BuildWide;
  result: EngineRun;
};

const ANSWERED: EngineRun = { status: 0, stdout: '', stderr: '' };
const PENDING: EngineRun = { status: undefined, stdout: '', stderr: '' };
const USAGE_FAILURE = 2;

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

/** The settings with the JDK the engine would take from the environment made explicit, so the calls that name it
 * and the calls that leave it out are the families of one request. */
function withJdk(settings: BuildWide, environment: EngineEnvironment): BuildWide {
  const jdk = defaultJdkOf(environment);
  return jdk === undefined || settings.some(([flag]) => flag === '--jdk')
    ? settings
    : [...settings, ['--jdk', jdk]];
}

type Group = [Held, ...Held[]];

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

type HandedBack =
  | { readonly kind: 'read'; readonly families: ReadonlyMap<string, EngineRun> }
  | { readonly kind: 'unreadable' };

function handedBackOf(file: string): HandedBack {
  try {
    const families = listOf(fieldOf(parseJson(readFileSync(file, 'utf8')), 'families'));
    return {
      kind: 'read',
      families: new Map(
        families.map((family) => [
          textOf(fieldOf(family, 'name')),
          {
            status: numberOr(fieldOf(family, 'status'), USAGE_FAILURE),
            stdout: '',
            stderr: `${textOf(fieldOf(family, 'reason'))}\n`,
          },
        ]),
      ),
    };
  } catch {
    return { kind: 'unreadable' };
  }
}

type Finish = () => void;
type Start = () => Finish;
type Pool = {
  readonly launch: EngineLaunch;
  readonly width: number;
  readonly log: EngineLog | undefined;
};

function failed(group: readonly Held[], error: unknown): void {
  for (const held of group.filter(({ result }) => result === PENDING)) {
    held.result = { status: undefined, stdout: '', stderr: messageOf(error) };
  }
}

function guarded(group: readonly Held[], start: Start): Start {
  return () => {
    let finish: Finish;
    try {
      finish = start();
    } catch (error) {
      return () => {
        failed(group, error);
      };
    }
    return () => {
      try {
        finish();
      } catch (error) {
        failed(group, error);
      }
    };
  };
}

function inWaves(starts: readonly Start[], width: number): void {
  const running = starts.slice(0, Math.max(1, width)).map((start) => start());
  const waiting = starts.slice(running.length);
  for (const finish of running) {
    finish();
    const next = waiting.shift();
    if (next !== undefined) {
      running.push(next());
    }
  }
}

function aloneStart(held: Held, launch: EngineLaunch): Start {
  return guarded([held], () => {
    const wait = launch(held.argumentList, held.options);
    return () => {
      held.result = wait();
    };
  });
}

function familyName(at: number): string {
  return `family-${String(at)}`;
}

function requestIn(
  directory: string,
  group: readonly Held[],
): { request: string; handBack: string } {
  const handBack = path.join(directory, 'hand-back.json');
  const request = path.join(directory, 'request.json');
  const families = group.map((held, at) => ({
    name: familyName(at),
    command: held.command,
    arguments: held.familyArguments,
  }));
  writeFileSync(request, JSON.stringify({ handBack, families }));
  return { request, handBack };
}

function whyAlone(ran: EngineRun): string {
  const said = ran.stderr.trim();
  if (said !== '') {
    return said;
  }
  return ran.status === 0 ? 'no hand-back file' : `exit status ${String(ran.status)}`;
}

type Together = {
  readonly group: readonly Held[];
  readonly handBack: string;
  readonly pool: Pool;
};

function runAlone({ group, pool }: Together, ran: EngineRun): void {
  pool.log?.write(
    `nitpicker: the engine could not answer ${String(group.length)} calls in one process, ` +
      `each runs alone: ${whyAlone(ran)}\n`,
  );
  inWaves(
    group.map((held) => aloneStart(held, pool.launch)),
    pool.width,
  );
}

function handBackTo(group: readonly Held[], families: ReadonlyMap<string, EngineRun>): void {
  for (const [at, held] of group.entries()) {
    held.result = families.get(familyName(at)) ?? ANSWERED;
  }
}

function answered(together: Together, ran: EngineRun): void {
  const { group, handBack } = together;
  const handedBack: HandedBack = ran.status === 0 ? handedBackOf(handBack) : { kind: 'unreadable' };
  if (ran.status === undefined && ran.stderr === NOT_FINISHED) {
    for (const held of group) {
      held.result = ran;
    }
  } else if (handedBack.kind === 'unreadable') {
    runAlone(together, ran);
  } else {
    handBackTo(group, handedBack.families);
  }
}

function togetherStart(group: Group, pool: Pool): Start {
  return guarded(group, () => {
    const [first] = group;
    const directory = mkdtempSync(path.join(tmpdir(), 'nitpicker-module-'));
    function cleaned(): void {
      rmSync(directory, { recursive: true, force: true });
    }
    try {
      const { request, handBack } = requestIn(directory, group);
      const wait = pool.launch(
        [...buildWideArguments(first.settings), 'java-module', request],
        first.options,
      );
      return () => {
        try {
          answered({ group, handBack, pool }, wait());
        } finally {
          cleaned();
        }
      };
    } catch (error) {
      cleaned();
      throw error;
    }
  });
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
 * that cannot be a family, a group of one, and every call of a request the engine could not answer (a usage
 * failure, no hand-back file, a process that was killed) run alone, as `launch` starts them; a request that did not
 * finish in time ends every call it holds. No more than `width` processes run at once.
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
        group.length === 1 ? aloneStart(group[0], launch) : togetherStart(group, pool),
      ),
      width,
    );
  }
  return (argumentList, options): EngineHandle => {
    const family = familyOf(argumentList);
    const settings = family === undefined ? undefined : buildWideOf(family.familyArguments);
    if (family === undefined || settings === undefined) {
      return launch(argumentList, options);
    }
    const held: Held = {
      argumentList,
      options,
      ...family,
      settings: withJdk(settings, options.environment),
      result: PENDING,
    };
    pending.push(held);
    return () => {
      if (held.result === PENDING) {
        flush();
      }
      return held.result;
    };
  };
}
