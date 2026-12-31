import { writeFileSync } from 'node:fs';
import {
  stepsAsked,
  valueOf,
} from '../../../../../shared/engine-checks/project-checks/test-support/engine-answer.mts';
import type { EngineRun } from '../engine-rules.mts';

/** A stand-in for the engine that answers each command of a run of several with `answer`. */
export function eachStep(answer: (argumentList: readonly string[]) => void): EngineRun {
  return (argumentList) => {
    const steps = stepsAsked(argumentList);
    for (const step of steps) {
      answer(step);
    }
    writeFileSync(valueOf(argumentList, '--out') ?? '', 'null\n'.repeat(steps.length));
    return { status: 0, stderr: '' };
  };
}
