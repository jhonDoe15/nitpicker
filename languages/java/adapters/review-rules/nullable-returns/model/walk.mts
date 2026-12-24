import { lastOf } from '../../../../../../shared/lists/lists.mts';

export function walkWhile(start: number, step: number, going: (at: number) => boolean): number {
  const steps = [start];
  for (const at of steps) {
    if (going(at)) {
      steps.push(at + step);
    }
  }
  return lastOf(steps, start);
}
