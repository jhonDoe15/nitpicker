import { fieldOf, fieldsOf, listOf } from '../../../../../shared/values/readers.mts';
import type { IndexRoots } from '../source-facts/source-index.mts';
import { withoutNeverReturningNulls } from './never-returns.mts';
import { withoutBoundFields } from './unwritten-fields.mts';

// `everyRoot` covers all modules of the build: whether a call never returns may depend on another
// module's classes, and on whether any source of the project uses the Play 2 API.
export function withoutSourceBackedSpotbugs(
  log: unknown,
  roots: IndexRoots,
  neverReturns: readonly string[] = [],
  everyRoot: IndexRoots = roots,
): unknown {
  return {
    ...fieldsOf(log),
    runs: listOf(fieldOf(log, 'runs')).map((run) => ({
      ...fieldsOf(run),
      results: withoutBoundFields(
        withoutNeverReturningNulls(listOf(fieldOf(run, 'results')), everyRoot, neverReturns),
        roots,
      ),
    })),
  };
}
