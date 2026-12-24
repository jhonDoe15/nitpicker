import { lastOf } from '../../../../../../shared/lists/lists.mts';
import type { Token } from '../../../reuse/jvm-reuse-types.mts';

const QUALIFIED_STEP = -2;

export function walkWhile(start: number, step: number, going: (at: number) => boolean): number {
  const steps = [start];
  for (const at of steps) {
    if (going(at)) {
      steps.push(at + step);
    }
  }
  return lastOf(steps, start);
}

export function dottedStart(tokens: readonly Token[], last: number): number {
  return walkWhile(
    last,
    QUALIFIED_STEP,
    (start) => tokens[start - 1]?.text === '.' && tokens[start - 2]?.kind === 'identifier',
  );
}
