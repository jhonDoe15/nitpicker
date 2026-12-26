import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { runTemporaryFolder } from '../../../processes/run-folder/run-folder.mts';
import {
  NOT_FINISHED,
  type EngineEnvironment,
  type EngineLaunch,
  type EngineLog,
  type EngineRun,
} from '../../engine-run.mts';
import {
  fieldOf,
  listOf,
  messageOf,
  numberOr,
  parseJson,
  textOf,
} from '../../../values/readers.mts';
import { buildWideArguments, type BuildWide } from '../module-settings.mts';

export type Held = {
  readonly argumentList: readonly string[];
  readonly options: { readonly binary: string; readonly environment: EngineEnvironment };
  readonly command: string;
  readonly familyArguments: readonly string[];
  readonly settings: BuildWide;
  readonly result: () => EngineRun;
  readonly settle: (run: EngineRun) => void;
};

const ANSWERED: EngineRun = { status: 0, stdout: '', stderr: '' };
export const PENDING: EngineRun = { status: undefined, stdout: '', stderr: '' };
const USAGE_FAILURE = 2;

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
export type Start = () => Finish;
export type Pool = {
  readonly launch: EngineLaunch;
  readonly width: number;
  readonly log: EngineLog | undefined;
};

function failed(group: readonly Held[], error: unknown): void {
  for (const held of group.filter(({ result }) => result() === PENDING)) {
    held.settle({ status: undefined, stdout: '', stderr: messageOf(error) });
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

export function inWaves(starts: readonly Start[], width: number): void {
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

export function aloneStart(held: Held, launch: EngineLaunch): Start {
  return guarded([held], () => {
    const wait = launch(held.argumentList, held.options);
    return () => {
      held.settle(wait());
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

export type Group = [Held, ...Held[]];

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

function answered(together: Together, ran: EngineRun): void {
  const { group, handBack } = together;
  const handedBack: HandedBack = ran.status === 0 ? handedBackOf(handBack) : { kind: 'unreadable' };
  if (ran.status === undefined && ran.stderr === NOT_FINISHED) {
    for (const held of group) {
      held.settle(ran);
    }
  } else if (handedBack.kind === 'unreadable') {
    runAlone(together, ran);
  } else {
    for (const [at, held] of group.entries()) {
      held.settle(handedBack.families.get(familyName(at)) ?? ANSWERED);
    }
  }
}

function sorted(settings: BuildWide): BuildWide {
  return settings.toSorted(([left], [right]) => left.localeCompare(right));
}

export function togetherStart(group: Group, pool: Pool): Start {
  return guarded(group, () => {
    const [first] = group;
    const directory = mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-module-'));
    function cleaned(): void {
      rmSync(directory, { recursive: true, force: true });
    }
    try {
      const { request, handBack } = requestIn(directory, group);
      const wait = pool.launch(
        [...buildWideArguments(sorted(first.settings)), 'java-module', request],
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
