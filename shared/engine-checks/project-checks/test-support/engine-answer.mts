import { readFileSync, writeFileSync } from 'node:fs';
import type { EngineHooks } from '../../../engine/engine-run.mts';
import { listOf, textOf } from '../../../values/readers.mts';
import type { ProjectCheckRequest } from '../engine-rule-findings.mts';

const ENDED = { status: 0, stdout: '', stderr: '' };

export function requestFor(files: readonly string[]): ProjectCheckRequest {
  return {
    projectRoot: '/project',
    files,
    environment: { NITPICKER_ENGINE: process.execPath },
    analyzerName: 'structure',
    exceptions: undefined,
  };
}

export function valueOf(argumentList: readonly string[], flag: string): string | undefined {
  const at = argumentList.indexOf(flag);
  return at === -1 ? undefined : argumentList[at + 1];
}

/** The commands that a run of the engine is asked for. */
export function stepsAsked(argumentList: readonly string[]): readonly string[][] {
  const lines = readFileSync(valueOf(argumentList, '--steps') ?? '', 'utf8')
    .trim()
    .split('\n');
  return lines.map((line) => listOf(JSON.parse(line)).map((word) => textOf(word)));
}

/** An engine whose steps each answer with what `answerOf` says about them. */
export function answeringSteps(answerOf: (step: readonly string[]) => object): EngineHooks {
  return {
    run: (argumentList) => {
      const steps = stepsAsked(argumentList);
      for (const step of steps) {
        writeFileSync(valueOf(step, '--out') ?? '', JSON.stringify(answerOf(step)));
      }
      writeFileSync(valueOf(argumentList, '--out') ?? '', steps.map(() => 'null').join('\n'));
      return ENDED;
    },
  };
}

export function answering(output: object): EngineHooks {
  return answeringSteps(() => output);
}
