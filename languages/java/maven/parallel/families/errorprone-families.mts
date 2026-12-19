import type { EngineSteps } from '../../../../../shared/engine/module/engine-steps.mts';
import { gatheredSets, type SetOutcome } from '../../../builds/errorprone/engine-sets.mts';
import {
  errorProneSetSteps,
  writeSetOutcomes,
} from '../../../builds/errorprone/errorprone-engine.mts';
import type { Modular } from '../../compile-sets/compile-sets.mts';
import {
  compileLeftOf,
  modularOf,
  prepared,
  runErrorProne,
  type ErrorProneContext,
  type Prepared,
} from '../../errorprone/maven-errorprone.mts';

type Started = {
  readonly modular: Modular;
  readonly ready: Prepared;
  readonly sets: EngineSteps<SetOutcome>[] | undefined;
};

function startedOrFailed(context: ErrorProneContext): Started | 'none' | 'failed' {
  try {
    const modular = modularOf(context);
    const ready = prepared(context, modular);
    return ready === undefined
      ? 'none'
      : { modular, ready, sets: errorProneSetSteps(ready.plan, context.environment) };
  } catch {
    return 'failed';
  }
}

/**
 * Error Prone of one module as engine families, to run beside the module's other families (see
 * `runEngineFamilies`): one per source set, each its set's engine step (see `errorProneSetSteps`). The set that
 * ends last writes the engine's rows and plans and compiles what the engine left, in one Error Prone run for the
 * handed-back sets only, as `runErrorProne` does. When the arguments files or the JDK cannot be prepared, one family
 * that runs `runErrorProne` whole, which skips or retries the module as it would on its own.
 */
export function errorProneFamilies(context: ErrorProneContext): EngineSteps<void>[] {
  const started = startedOrFailed(context);
  if (started === 'none') {
    return [];
  }
  if (started === 'failed') {
    return gatheredSets([], () => {
      runErrorProne(context);
    });
  }
  const { modular, ready, sets } = started;
  return gatheredSets(sets ?? [], (outcomes) => {
    if (sets !== undefined) {
      writeSetOutcomes(ready.plan, outcomes);
    }
    compileLeftOf(context, modular, ready);
  });
}
