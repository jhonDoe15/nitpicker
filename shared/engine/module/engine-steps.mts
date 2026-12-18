import {
  runEngineSync,
  startEngine,
  type EngineEnvironment,
  type EngineHandle,
  type EngineLaunch,
  type EngineRun,
  type EngineStart,
} from '../engine-run.mts';
import { TOOL_RUN_CEILING_MS } from '../../processes/deadlines.mts';

export type EngineStep = {
  readonly argumentList: readonly string[];
  readonly binary: string;
  readonly environment: EngineEnvironment;
  readonly timeoutMs?: number | undefined;
};

/** A family's work around its engine calls: it yields each call and is resumed with how that call ended. */
export type EngineSteps<T> = Generator<EngineStep, T, EngineRun>;

export type StepsOutcome =
  { readonly ok: true; readonly value: unknown } | { readonly ok: false; readonly error: unknown };

const blocking: EngineStart = (argumentList, options) => runEngineSync(argumentList, options);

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
  while (step.done !== true) {
    const { argumentList, ...options } = step.value;
    step = resumed(steps, () => run(argumentList, options));
  }
  return step.value;
}

type Advance = () => IteratorResult<EngineStep, unknown>;

export type TogetherOptions = {
  /** Starts the calls with no deadline of their own: all of a round's calls start before the first wait. */
  readonly launch: EngineLaunch;
  /** Starts a call that carries its own deadline, beside the others. */
  readonly start?: ((step: EngineStep) => EngineHandle) | undefined;
};

function startAlone({ argumentList, timeoutMs, ...options }: EngineStep): EngineHandle {
  return startEngine(argumentList, { ...options, timeoutMs: timeoutMs ?? TOOL_RUN_CEILING_MS });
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
  const advanced = (at: number, advance: Advance): EngineStep | undefined => {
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
  };
  const started = (step: EngineStep): EngineHandle => {
    try {
      return step.timeoutMs === undefined
        ? launch(step.argumentList, { binary: step.binary, environment: step.environment })
        : start(step);
    } catch (error) {
      return () => {
        throw error;
      };
    }
  };
  let round = families.map((steps, at) => advanced(at, () => steps.next()));
  while (round.some((step) => step !== undefined)) {
    const handles = round.map((step) => (step === undefined ? undefined : started(step)));
    round = handles.map((handle, at) => {
      const steps = families[at];
      return handle === undefined || steps === undefined
        ? undefined
        : advanced(at, () => resumed(steps, handle));
    });
  }
  return outcomes;
}
