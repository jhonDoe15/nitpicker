import {
  engineLaunch,
  runEngineSync,
  startEngine,
  type EngineEnvironment,
  type EngineHandle,
  type EngineLaunch,
  type EngineRun,
  type EngineStart,
} from '../engine-run.mts';
import { buildCallLaunch } from './module-launch.mts';
import { hasSessions } from './session/session-launch.mts';
import { drawnItems } from '../../traversal.mts';

export type EngineStep = {
  readonly argumentList: readonly string[];
  readonly binary: string;
  readonly environment: EngineEnvironment;
  readonly timeoutMs?: number | undefined;
};

/** A family that only throws `error`, for work that failed before it could start. */
export function* failedSteps(error: unknown): EngineSteps<never> {
  yield* [];
  throw error;
}

/** A family's work around its engine calls: it yields each call and is resumed with how that call ended. */
export type EngineSteps<T> = Generator<EngineStep, T, EngineRun>;

export type StepsOutcome =
  { readonly ok: true; readonly value: unknown } | { readonly ok: false; readonly error: unknown };

function blocking(argumentList: readonly string[], options: Parameters<EngineStart>[1]): EngineRun {
  const { timeoutMs } = options;
  if (timeoutMs === undefined) {
    return buildCallLaunch(engineLaunch({}, 'blocking'))(argumentList, options)();
  }
  return hasSessions()
    ? startAlone({ argumentList, ...options, timeoutMs })()
    : runEngineSync(argumentList, options);
}

function resumed<T>(steps: EngineSteps<T>, ran: () => EngineRun): IteratorResult<EngineStep, T> {
  let result: EngineRun;
  try {
    result = ran();
  } catch (error) {
    return steps.throw(error);
  }
  return steps.next(result);
}

/**
 * Runs one family on its own: each call it yields runs to its end before the family goes on. A call that throws
 * throws inside the family, where it was yielded.
 */
export function runSteps<T>(steps: EngineSteps<T>, run: EngineStart = blocking): T {
  let step = steps.next();
  for (const { argumentList, ...options } of drawnItems(() =>
    step.done === true ? undefined : step.value,
  )) {
    step = resumed(steps, () => run(argumentList, options));
  }
  if (step.done !== true) {
    throw new Error('The engine steps stopped before they finished');
  }
  return step.value;
}

type TimedStep = EngineStep & { readonly timeoutMs: number };

type Advance = () => IteratorResult<EngineStep, unknown>;

export type TogetherOptions = {
  /** Starts the calls with no deadline of their own: all of a round's calls start before the first wait. */
  readonly launch: EngineLaunch;
  /** Starts a call that carries its own deadline, beside the others. */
  readonly start?: ((step: TimedStep) => EngineHandle) | undefined;
};

function startAlone({ argumentList, timeoutMs, ...options }: TimedStep): EngineHandle {
  const launch = buildCallLaunch((args, how) => startEngine(args, { ...how, timeoutMs }));
  return launch(argumentList, options);
}

/**
 * Runs several families in rounds: every family runs to its next engine call, all of those calls start (a
 * `moduleLaunch` sends them to one process), and each family is resumed with its own result, until all are done.
 * A family that throws stops alone, as does one whose call cannot start or end (the error is thrown inside it);
 * its error is in its outcome, in the order the families were given.
 */
export function runStepsTogether(
  families: readonly EngineSteps<unknown>[],
  { launch, start = startAlone }: TogetherOptions,
): StepsOutcome[] {
  const outcomes: StepsOutcome[] = families.map(() => ({ ok: true, value: undefined }));
  function advanced(at: number, advance: Advance): EngineStep | undefined {
    try {
      const step = advance();
      if (step.done === true) {
        outcomes[at] = { ok: true, value: step.value };
        return undefined;
      }
      return step.value;
    } catch (error) {
      outcomes[at] = { ok: false, error };
      return undefined;
    }
  }
  function started(step: EngineStep): EngineHandle {
    try {
      const { timeoutMs } = step;
      return timeoutMs === undefined
        ? launch(step.argumentList, { binary: step.binary, environment: step.environment })
        : start({ ...step, timeoutMs });
    } catch (error) {
      return () => {
        throw error;
      };
    }
  }
  let round = families.map((steps, at) => advanced(at, () => steps.next()));
  for (const current of drawnItems(() =>
    round.some((step) => step !== undefined) ? round : undefined,
  )) {
    const handles = current.map((step) => (step === undefined ? undefined : started(step)));
    round = handles.map((handle, at) => {
      const steps = families[at];
      return handle === undefined || steps === undefined
        ? undefined
        : advanced(at, () => resumed(steps, handle));
    });
  }
  return outcomes;
}
