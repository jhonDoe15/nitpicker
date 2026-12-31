import { setImmediate } from 'node:timers/promises';
import { type ProcessResult, wasInterrupted } from '../../../shared/processes/process-failure.mts';
import { fieldOf } from '../../../shared/values/readers.mts';
import { restoreJournal } from '../dry-run/restore.mts';
import type { Journal } from '../dry-run/journal-types.mts';
import type { FixInvocation, FixWriter } from '../typed/fix-types.mts';

type Executor = (invocation: FixInvocation) => unknown;

export type InterruptGuard = {
  readonly executor: (run: Executor) => Executor;
  readonly writer: (writer: FixWriter) => FixWriter;
  readonly stopIfInterrupted: () => void;
  readonly settle: (error: unknown, journal?: Journal) => Promise<never>;
};

function isProcessResult(value: unknown): value is ProcessResult {
  return typeof value === 'object' && value !== null;
}

function endedByInterrupt(result: unknown): boolean {
  return isProcessResult(result) && !fieldOf(result, 'error') && wasInterrupted(result);
}

function endOf(result: unknown): string {
  const signal = fieldOf(result, 'signal');
  return typeof signal === 'string' ? signal : `exit status ${String(fieldOf(result, 'status'))}`;
}

function restoredAfter(stopped: Error, journal: Journal | undefined): Error {
  const problems = journal === undefined ? [] : restoreJournal(journal);
  return problems.length === 0
    ? stopped
    : new Error(`${stopped.message}; could not restore ${problems.join('; ')}`);
}

export function interruptGuard(): InterruptGuard {
  const state: { stopped?: Error } = {};
  function stopIfInterrupted(): void {
    if (state.stopped !== undefined) {
      throw state.stopped;
    }
  }
  return {
    stopIfInterrupted,
    executor: (run) => (invocation) => {
      stopIfInterrupted();
      const result = run(invocation);
      if (endedByInterrupt(result)) {
        state.stopped = new Error(
          `--fix stopped: ${invocation.operation} was interrupted (${endOf(result)})`,
        );
      }
      stopIfInterrupted();
      return result;
    },
    writer: (writer) => ({
      ...writer,
      apply: (...request) => {
        stopIfInterrupted();
        return writer.apply(...request);
      },
    }),
    async settle(error, journal) {
      if (state.stopped === undefined) {
        throw error;
      }
      const stopped = restoredAfter(state.stopped, journal);
      await setImmediate();
      await setImmediate();
      throw stopped;
    },
  };
}
