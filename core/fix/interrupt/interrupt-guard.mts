import { writeSync } from 'node:fs';
import { setImmediate } from 'node:timers/promises';
import { type ProcessResult, wasInterrupted } from '../../../shared/processes/process-failure.mts';
import { fieldOf } from '../../../shared/values/readers.mts';
import { restoreJournal } from '../dry-run/restore.mts';
import { trackCleanup } from '../../tooling/temporary-files.mts';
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

function restoreWritten(journal: Journal): string[] {
  const originals = new Map([...journal.originals].filter(([file]) => journal.fixed.has(file)));
  return restoreJournal({ ...journal, originals });
}

function restoredAfter(stopped: Error, journal: Journal | undefined): Error {
  const problems = journal === undefined ? [] : restoreWritten(journal);
  return problems.length === 0
    ? stopped
    : new Error(`${stopped.message}; could not restore ${problems.join('; ')}`);
}

async function handlePendingSignals(): Promise<void> {
  await setImmediate();
  await setImmediate();
}

function say(message: string): void {
  writeSync(2, `nitpicker: ${message}\n`);
}

function putBack(journal: Journal): void {
  if (journal.fixed.size === 0) {
    return;
  }
  const problems = restoreWritten(journal);
  say(
    problems.length === 0
      ? '--fix was stopped before it finished; the files it had changed were put back'
      : `--fix was stopped before it finished; could not restore ${problems.join('; ')}`,
  );
}

export async function puttingBackOnExit<Result>(
  journal: Journal,
  run: () => Promise<Result>,
): Promise<Result> {
  const untrack = trackCleanup(() => {
    putBack(journal);
  });
  try {
    return await run();
  } finally {
    await handlePendingSignals();
    untrack();
  }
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
          `--fix stopped: ${String(invocation.operation)} was interrupted (${endOf(result)})`,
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
      const untrack = trackCleanup(() => {
        say(stopped.message);
      });
      await handlePendingSignals();
      untrack();
      throw stopped;
    },
  };
}
