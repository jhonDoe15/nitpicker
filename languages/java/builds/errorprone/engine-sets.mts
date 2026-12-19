import { availableParallelism } from 'node:os';
import { machineMemory } from '../../../../shared/processes/machine-capacity.mts';
import {
  engineLaunch,
  type EngineEnvironment,
  type EngineHandle,
  type EngineHooks,
  type EngineLaunch,
  type EngineRun,
} from '../../../../shared/engine/engine-run.mts';
import { moduleLaunch } from '../../../../shared/engine/module/module-launch.mts';
import type { EngineStep, EngineSteps } from '../../../../shared/engine/module/engine-steps.mts';
import { drawnItems } from '../../../../shared/traversal.mts';
import { toolSlots } from '../../maven/parallel/slots/tool-slots.mts';
import { messageOf } from '../../../../shared/values/readers.mts';
import type { EngineDiagnostic } from './engine-diagnostics.mts';
import { wholeRecordOfFile, type PlanRecord } from './skip/plan-record.mts';

/**
 * `cpus` and `memory` (bytes) size the pool and default to the machine's (see `poolWidth`). A
 * `launch` hook starts one engine call and returns its wait; a `run` hook runs each call to its end
 * before the next starts. `oneProcess` `'on'` (`'auto'`, the default, without hooks) holds the sets
 * for `java-module` (see `setsLaunch`).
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
  readonly javaHome: string;
  readonly record: (record: PlanRecord) => void;
  readonly log: { write(text: string): unknown };
};

export type SetShared = Omit<SetSetting, 'record' | 'log'>;

/** The engine work of one arguments file: it yields its engine call and returns the set's rows. */
export type SetSteps = (file: string, setting: SetSetting) => EngineSteps<EngineDiagnostic[]>;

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
  setting.record(wholeRecordOfFile(file, reason));
  return [];
}

/**
 * The step form of one source set's Error Prone engine work, with its own plan records and log lines: a family for
 * `runStepsTogether` beside a module's other engine families, or one set of `runSets`. A set whose work fails before,
 * during or after its engine call is recorded whole for Error Prone; the family itself never fails.
 */
export function* errorProneSteps(
  file: string,
  shared: SetShared,
  steps: SetSteps,
): EngineSteps<SetOutcome> {
  const records: PlanRecord[] = [];
  const lines: string[] = [];
  const setting = {
    ...shared,
    record: (item: PlanRecord) => {
      records.push(item);
    },
    log: { write: (text: string) => lines.push(text) },
  };
  try {
    const diagnostics = yield* steps(file, setting);
    return { diagnostics, records, lines };
  } catch (error) {
    return { diagnostics: wholeAfter(file, error, setting), records, lines };
  }
}

/**
 * Families that each run one set's steps; the family whose set ends last hands every outcome, in the sets' order, to
 * `done`, so work that needs all of them (writing the module's reports, compiling what the engine left) runs once,
 * inside the families. With no sets, one family that only calls `done`.
 */
export function gatheredSets(
  sets: readonly EngineSteps<SetOutcome>[],
  done: (outcomes: readonly SetOutcome[]) => void,
): EngineSteps<void>[] {
  const ended = new Map<number, SetOutcome>();
  function* gathered(set: EngineSteps<SetOutcome> | undefined, at: number): EngineSteps<void> {
    if (set !== undefined) {
      ended.set(at, yield* set);
    }
    if (ended.size === sets.length) {
      const outcomes = sets.flatMap((_, index) => {
        const outcome = ended.get(index);
        return outcome === undefined ? [] : [outcome];
      });
      done(outcomes);
    }
  }
  return sets.length === 0 ? [gathered(undefined, 0)] : sets.map((set, at) => gathered(set, at));
}

function launchedStep(step: EngineStep, launch: EngineLaunch): EngineHandle {
  try {
    return launch(step.argumentList, { binary: step.binary, environment: step.environment });
  } catch (error) {
    return () => {
      throw error;
    };
  }
}

function resumedWith<T>(
  steps: EngineSteps<T>,
  handle: EngineHandle,
): IteratorResult<EngineStep, T> {
  let result: EngineRun;
  try {
    result = handle();
  } catch (error) {
    return steps.throw(error);
  }
  return steps.next(result);
}

/**
 * Runs steps to their first engine call and starts it; the returned wait resumes them with its result, and runs any
 * later call to its end before going on. A call that cannot start or end is thrown inside the steps.
 */
function startedSteps<T>(steps: EngineSteps<T>, launch: EngineLaunch): () => T {
  const first = steps.next();
  const handle = first.done === true ? undefined : launchedStep(first.value, launch);
  return () => {
    let step = handle === undefined ? first : resumedWith(steps, handle);
    for (const next of drawnItems(() => (step.done === true ? undefined : step.value))) {
      step = resumedWith(steps, launchedStep(next, launch));
    }
    if (step.done !== true) {
      throw new Error('The Error Prone steps stopped before they finished');
    }
    return step.value;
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
 * Runs the steps of every set (see `errorProneSteps`) at once, as many as `width` (by default `poolWidth`) allows:
 * the calls share no file, and many sets at a few hundred MB each must not run the machine out of memory.
 * Outcomes come back in the sets' order whatever order the calls finish in.
 */
export function runSets<T>(
  sets: readonly EngineSteps<T>[],
  {
    launch,
    cpus = availableParallelism(),
    memory = machineMemory(),
    width = poolWidth(sets.length, { cpus, memory }),
  }: {
    launch: EngineLaunch;
    cpus?: number | undefined;
    memory?: number | undefined;
    width?: number | undefined;
  },
): T[] {
  return waitedInStartOrder(sets.map((set) => () => startedSteps(set, launch)), width);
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
