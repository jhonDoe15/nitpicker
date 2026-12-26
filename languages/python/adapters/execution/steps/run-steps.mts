import { attempt } from '../../../../../shared/values/attempt/attempt.mts';
import { fieldOf, messageOf } from '../../../../../shared/values/readers.mts';
import type { ToolFailure } from '../../typed/runner/runner-types.mts';

type Finish = () => void;
export type Step = () => Finish;

export function whole(run: () => void): Step {
  return () => {
    run();
    return () => undefined;
  };
}

function failureOf(error: unknown): ToolFailure {
  const rule = fieldOf(error, 'rule');
  return {
    rule: typeof rule === 'string' ? rule : 'python-failed',
    message: messageOf(error),
  };
}

export function runSteps(steps: readonly Step[]): ToolFailure[] {
  const begun = steps.map((step) => attempt(step));
  return begun.flatMap((start) => {
    const end = start.ok ? attempt(start.value) : start;
    return end.ok ? [] : [failureOf(end.error)];
  });
}
