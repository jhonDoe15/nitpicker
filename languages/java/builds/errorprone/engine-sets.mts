import { availableParallelism } from 'node:os';
import { TOOL_RUN_CEILING_MS } from '../../../../shared/processes/deadlines.mts';
import {
  startEngine,
  type EngineEnvironment,
  type EngineHooks,
  type EngineLaunch,
  type EngineLog,
} from '../../../../shared/engine/engine-run.mts';
import { messageOf } from '../../../../shared/values/readers.mts';
import type { EngineDiagnostic } from './engine-diagnostics.mts';
import { wholeRecordOfFile, type PlanRecord } from './skip/plan-record.mts';

/**
 * `launch` starts one engine call and returns its wait; `cpus` sizes the pool. Both default to the
 * machine: a detached engine per source set, at most half the cores at once. A `run` hook runs each
 * call to its end before the next starts.
 */
export type ErrorProneHooks = EngineHooks & {
  readonly launch?: EngineLaunch;
  readonly cpus?: number;
};

/** What one source set's engine step reads and writes: its own plan records and log lines. */
export type SetSetting = {
  readonly binary: string;
  readonly environment: EngineEnvironment;
  readonly launch: EngineLaunch;
  readonly javaHome: string;
  readonly records: PlanRecord[];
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
  shared: Omit<SetSetting, 'records' | 'log'>,
  start: SetStart,
): () => SetOutcome {
  const records: PlanRecord[] = [];
  const lines: string[] = [];
  const setting = { ...shared, records, log: { write: (text: string) => lines.push(text) } };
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

/** The engine launch the hooks ask for: a test's `launch`, a blocking `run`, or a detached engine. */
export function launchOf({ run, launch }: ErrorProneHooks): EngineLaunch {
  if (launch !== undefined) {
    return launch;
  }
  if (run !== undefined) {
    return (argumentList, options) => {
      const result = run(argumentList, options);
      return () => result;
    };
  }
  return (argumentList, options) =>
    startEngine(argumentList, { ...options, timeoutMs: TOOL_RUN_CEILING_MS });
}

/**
 * Runs the engine step of every arguments file at once, at most min(sets, cores / 2): the calls
 * share no file, and many sets at a few hundred MB each must not run the machine out of memory.
 * Outcomes and log lines come back in arguments-file order whatever order the calls finish in.
 * A set that fails while starting or waiting is recorded whole for Error Prone; others still report.
 */
export function runSets(
  files: readonly string[],
  shared: Omit<SetSetting, 'records' | 'log'>,
  {
    start,
    cpus = availableParallelism(),
    log,
  }: { start: SetStart; cpus?: number | undefined; log?: EngineLog | undefined },
): readonly SetOutcome[] {
  const width = Math.max(1, Math.min(files.length, Math.floor(cpus / 2)));
  const outcomes = waitedInStartOrder(
    files.map((file) => () => startSet(file, shared, start)),
    width,
  );
  for (const line of outcomes.flatMap((outcome) => outcome.lines)) {
    log?.write(line);
  }
  return outcomes;
}
