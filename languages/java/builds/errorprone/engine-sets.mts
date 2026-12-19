import { availableParallelism } from 'node:os';
import { machineMemory } from '../../../../shared/processes/machine-capacity.mts';
import {
  engineLaunch,
  type EngineEnvironment,
  type EngineHooks,
  type EngineLaunch,
  type EngineLog,
} from '../../../../shared/engine/engine-run.mts';
import { moduleLaunch } from '../../../../shared/engine/module/module-launch.mts';
import { toolSlots } from '../../maven/parallel/slots/tool-slots.mts';
import { messageOf } from '../../../../shared/values/readers.mts';
import type { EngineDiagnostic } from './engine-diagnostics.mts';
import { wholeRecordOfFile, type PlanRecord } from './skip/plan-record.mts';

/**
 * `cpus` and `memory` (bytes) size the pool and default to the machine's (see `poolWidth`). A
 * `launch` hook starts one engine call and returns its wait; a `run` hook runs each call to its end
 * before the next starts. `oneProcess` `'on'` (`'auto'`, the default, without hooks) holds the sets for `java-module` (see `setsLaunch`).
 */
export type ErrorProneHooks = EngineHooks & {
  readonly cpus?: number;
  readonly memory?: number;
  readonly oneProcess?: 'on' | 'off' | 'auto';
};

const MIB = 1024 ** 2;
const ENGINE_CALL_PEAK_BYTES = 384 * MIB;
const TOOL_SLOTS_MEMORY_SHARE = 0.75;

/** What one source set's engine step reads and writes: its own plan records and log lines. */
export type SetSetting = {
  readonly binary: string;
  readonly environment: EngineEnvironment;
  readonly launch: EngineLaunch;
  readonly javaHome: string;
  readonly records: PlanRecord[];
  readonly record: (record: PlanRecord) => void;
  readonly log: { write(text: string): unknown };
};

/** Starts the engine on one arguments file; the returned function waits and returns its rows. */
export type SetStart = (file: string, setting: SetSetting) => () => EngineDiagnostic[];

export type SetOutcome = {
  readonly diagnostics: readonly EngineDiagnostic[];
  readonly records: readonly PlanRecord[];
  readonly lines: readonly string[];
};

function wholeAfter(file: string, error: unknown, setting: SetSetting): EngineDiagnostic[] {
  const reason = messageOf(error);
  setting.log.write(
    `nitpicker: the engine did not run its Error Prone checks, Error Prone runs them: ${reason}\n`,
  );
  setting.records.push(wholeRecordOfFile(file, reason));
  return [];
}

function startedOrWhole(file: string, setting: SetSetting, start: SetStart) {
  try {
    return start(file, setting);
  } catch (error) {
    const none = wholeAfter(file, error, setting);
    return () => none;
  }
}

function startSet(
  file: string,
  shared: Omit<SetSetting, 'records' | 'record' | 'log'>,
  start: SetStart,
): () => SetOutcome {
  const records: PlanRecord[] = [];
  const lines: string[] = [];
  function record(item: PlanRecord): void {
    records.push(item);
  }
  const setting = {
    ...shared,
    records,
    record,
    log: { write: (text: string) => lines.push(text) },
  };
  const finish = startedOrWhole(file, setting, start);
  return () => {
    try {
      return { diagnostics: finish(), records, lines };
    } catch (error) {
      return { diagnostics: wholeAfter(file, error, setting), records, lines };
    }
  };
}

function waitedInStartOrder<T>(starts: readonly (() => () => T)[], width: number): T[] {
  const running = starts.slice(0, width).map((start) => start());
  const waiting = starts.slice(width);
  const results: T[] = [];
  for (const wait of running) {
    results.push(wait());
    const next = waiting.shift();
    if (next !== undefined) {
      running.push(next());
    }
  }
  return results;
}

/**
 * How many engine calls of one project run at once: at most half the cores, and what fits in the
 * memory of one tool slot. The step runs in one of the toolSlots() workers a build runs at once, so
 * parallel projects share memory through the slots. A call peaks at 384 MiB: the engine measured
 * 230-280 MB on Error Prone calls, plus its node helper (about 40 MB), rounded up.
 */
export function poolWidth(
  sets: number,
  { cpus, memory }: { cpus: number; memory: number },
): number {
  const slotMemory = (memory * TOOL_SLOTS_MEMORY_SHARE) / toolSlots(cpus, memory);
  const byMemory = Math.floor(slotMemory / ENGINE_CALL_PEAK_BYTES);
  return Math.max(1, Math.min(sets, Math.floor(cpus / 2), byMemory));
}

/**
 * Runs the engine step of every arguments file at once, as many as `width` (by default `poolWidth`) allows: the calls
 * share no file, and many sets at a few hundred MB each must not run the machine out of memory.
 * Outcomes and log lines come back in arguments-file order whatever order the calls finish in.
 * A set that fails while starting or waiting is recorded whole for Error Prone; others still report.
 */
export function runSets(
  files: readonly string[],
  shared: Omit<SetSetting, 'records' | 'record' | 'log'>,
  {
    start,
    cpus = availableParallelism(),
    memory = machineMemory(),
    log,
    width = poolWidth(files.length, { cpus, memory }),
  }: {
    start: SetStart;
    cpus?: number | undefined;
    memory?: number | undefined;
    log?: EngineLog | undefined;
    width?: number | undefined;
  },
): readonly SetOutcome[] {
  const outcomes = waitedInStartOrder(
    files.map((file) => () => startSet(file, shared, start)),
    width,
  );
  for (const line of outcomes.flatMap((outcome) => outcome.lines)) {
    log?.write(line);
  }
  return outcomes;
}

/**
 * How the sets of one project start: by default every set is held for one `java-module` process per group of sets
 * with the same build-wide settings (see `moduleLaunch`), so all of them start before the first wait and `poolWidth`
 * bounds the processes instead; with a `launch` or `run` hook and no `oneProcess`, one call per set in the pool.
 */
export function setsLaunch(
  sets: number,
  hooks: ErrorProneHooks,
): { readonly launch: EngineLaunch; readonly width: number | undefined } {
  const { cpus = availableParallelism(), memory = machineMemory(), log } = hooks;
  const launch = engineLaunch(hooks, 'detached');
  const { oneProcess = 'auto' } = hooks;
  const unhooked = hooks.launch === undefined && hooks.run === undefined;
  return oneProcess === 'on' || (oneProcess === 'auto' && unhooked)
    ? {
        launch: moduleLaunch(launch, { log, width: poolWidth(sets, { cpus, memory }) }),
        width: sets,
      }
    : { launch, width: undefined };
}
