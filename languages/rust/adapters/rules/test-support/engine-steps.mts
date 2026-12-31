import { readFileSync, writeFileSync } from 'node:fs';
import type { EngineRun } from '../engine-rules.mts';

/** A stand-in for the engine that answers each command of a run of several with `answer`. */
export function eachStep(answer: (argumentList: readonly string[]) => void): EngineRun {
  return (argumentList) => {
    const after = (flag: string): string => argumentList[argumentList.indexOf(flag) + 1] ?? '';
    const steps = readFileSync(after('--steps'), 'utf8').trim().split('\n');
    for (const step of steps) {
      answer(JSON.parse(step) as string[]);
    }
    writeFileSync(after('--out'), 'null\n'.repeat(steps.length));
    return { status: 0, stderr: '' };
  };
}
