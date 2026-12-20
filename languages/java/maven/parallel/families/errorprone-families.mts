import type { EngineSteps } from '../../../../../shared/engine/module/engine-steps.mts';
import { gatheredSets, type SetOutcome } from '../../../builds/errorprone/engine-sets.mts';
import {
  errorProneSetSteps,
  writeSetOutcomes,
} from '../../../builds/errorprone/errorprone-engine.mts';
import {
  compileLeftOf,
  modularOf,
  prepared,
  runErrorProne,
  type ErrorProneContext,
  type Prepared,
} from '../../errorprone/maven-errorprone.mts';

type Started =
  | { readonly kind: 'none' }
  | { readonly kind: 'whole' }
  | {
      readonly kind: 'sets';
      readonly modular: boolean;
      readonly ready: Prepared;
      readonly sets: EngineSteps<SetOutcome>[];
    };

function startedOf(context: ErrorProneContext): Started {
  try {
    const modular = modularOf(context);
    const ready = prepared(context, modular);
    if (ready === undefined) {
      return { kind: 'none' };
    }
    const sets = errorProneSetSteps(ready.plan, context.environment);
    return sets === undefined ? { kind: 'whole' } : { kind: 'sets', modular, ready, sets };
  } catch {
    return { kind: 'whole' };
  }
}

/**
 * Error Prone of one module as engine families, to run beside the module's other families (see
 * `runEngineFamilies`): one per source set, each its set's engine step (see `errorProneSetSteps`). The set that
 * ends last writes the engine's rows and plans and compiles what the engine left, in one Error Prone run for the
 * handed-back sets only, as `runErrorProne` does. When the arguments files or the JDK cannot be prepared, or the
 * engine cannot read the JDK, one family that runs `runErrorProne` whole, which skips, retries or compiles the
 * module as it would on its own.
 */
export function errorProneFamilies(context: ErrorProneContext): EngineSteps<void>[] {
  const started = startedOf(context);
  if (started.kind === 'none') {
    return [];
  }
  if (started.kind === 'whole') {
    return gatheredSets([], () => {
      runErrorProne(context);
    });
  }
  const { modular, ready, sets } = started;
  return gatheredSets(sets, (outcomes) => {
    writeSetOutcomes(ready.plan, outcomes);
    compileLeftOf(context, modular, ready);
  });
}
