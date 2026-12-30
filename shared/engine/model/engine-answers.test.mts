import { writeFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import type { EngineHooks } from '../engine-run.mts';
import { engineAnswers, filesQuestion } from './engine-answers.mts';
import {
  stepsAsked,
  valueOf,
} from '../../engine-checks/project-checks/test-support/engine-answer.mts';

const ENVIRONMENT = { NITPICKER_ENGINE: process.execPath };
const FILES = { projectRoot: '/project', files: ['src/a.ts'] };
const QUESTIONS = ['helpers', 'stated-values'].map((command) => filesQuestion([command], FILES));
const STOPPED = { status: 2, line: 'cannot read the project' };

function answering(endings: readonly unknown[]): EngineHooks {
  return {
    run: (argumentList) => {
      for (const step of stepsAsked(argumentList)) {
        writeFileSync(valueOf(step, '--out') ?? '', JSON.stringify({ findings: [step[0]] }));
      }
      const ended = endings.map((ending) => JSON.stringify(ending)).join('\n');
      writeFileSync(valueOf(argumentList, '--out') ?? '', ended);
      return { status: 0, stdout: '', stderr: '' };
    },
  };
}

describe('the answers of one engine run', () => {
  it('has the answers of the commands beside one that stopped', () => {
    expect(engineAnswers(QUESTIONS, ENVIRONMENT, answering([STOPPED, null]))).toEqual([
      { ended: { status: 2, stdout: '', stderr: 'cannot read the project' } },
      { value: { findings: ['stated-values'] }, ended: { status: 0, stdout: '', stderr: '' } },
    ]);
  });

  it('has no answer when the run itself fails', () => {
    const ended = { status: undefined, stdout: '', stderr: 'killed by SIGKILL' };
    expect(engineAnswers(QUESTIONS, ENVIRONMENT, { run: () => ended })).toEqual([
      { ended },
      { ended },
    ]);
  });
});
