import { once } from '../../../../shared/values/caching/memoized.mts';
import { fieldOf } from '../../../../shared/values/readers.mts';

export type Libc = 'glibc' | 'other';

export function runningLibc(): Libc {
  const header = fieldOf(process.report.getReport(), 'header');
  return fieldOf(header, 'glibcVersionRuntime') === undefined ? 'other' : 'glibc';
}

export const libcOfProcess = once(runningLibc);
