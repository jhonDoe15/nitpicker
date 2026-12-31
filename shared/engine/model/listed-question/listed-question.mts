import { requiredSwitchCheck } from '../../../processes/environment.mts';
import {
  fileListArguments,
  type ListedFile,
  noteNoEngine,
  structureEngine,
} from '../../engine-files.mts';
import { NOT_FOUND } from '../../engine-run.mts';
import { NO_ENGINE_REASON, type NoticeStep } from '../../notices/engine-notices.mts';
import { noteFailedEngine, noteMissingEngine } from '../../notices/notice-scope.mts';
import type { EngineAnswer } from '../engine-facts.mts';
import type { EngineQuestion } from '../engine-answers.mts';

/** A question for a run of several, and what its answer says. */
export type Asked<Result> = {
  readonly questions: readonly EngineQuestion[];
  readonly result: (answers: readonly EngineAnswer[]) => Result | undefined;
};

type ListedRequest = {
  readonly files: readonly ListedFile[];
  readonly environment: Readonly<Record<string, string | undefined>>;
  readonly step: NoticeStep;
};

const checkNotRequired = requiredSwitchCheck('NITPICKER_STRUCTURE_ENGINE');
const UNASKED: Asked<never> = { questions: [], result: () => undefined };

/**
 * One command of the structure engine over listed files, for a run of several. Its result is
 * undefined without files, and when the engine is missing or the command fails, which a notice says.
 */
export function listedQuestion<Result>(
  command: string,
  { files, environment, step }: ListedRequest,
  read: (out: string) => Result,
): Asked<Result> {
  const engine = structureEngine(environment);
  if ('missing' in engine) {
    noteNoEngine(step, engine);
    return UNASKED;
  }
  if (files.length === 0) {
    return UNASKED;
  }
  let result: Result | undefined;
  let unread: unknown;
  return {
    questions: [
      {
        command: [command],
        argumentsIn: fileListArguments(files),
        read: (out) => {
          try {
            result = read(out);
          } catch (error) {
            unread = error;
          }
          return true;
        },
      },
    ],
    result: ([answer]) => {
      const ended = answer?.ended ?? NOT_FOUND;
      if (ended === NOT_FOUND) {
        noteMissingEngine(step, NO_ENGINE_REASON);
        return undefined;
      }
      if (ended.status !== 0 || unread !== undefined) {
        const why =
          unread === undefined
            ? `${command} ended with status ${String(ended.status)}: ${ended.stderr.trim()}`
            : `its output could not be read: ${String(unread)}`;
        checkNotRequired(environment, why, unread);
        noteFailedEngine(step, command, ended);
        return undefined;
      }
      return result;
    },
  };
}
