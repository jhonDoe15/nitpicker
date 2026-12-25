import type { GitHub } from '../github.mts';
import type { History } from '../history/history.mts';
import type { Writes } from '../writes/writes.mts';

type Writer = { write(text: string): unknown };

export type Streams = { readonly out: Writer; readonly err: Writer };

export type Run = {
  readonly github: GitHub;
  readonly apply: boolean;
  readonly streams: Streams;
  readonly history: () => History;
  readonly writes: Writes;
};

export function say(run: Run, line: string): void {
  run.streams.out.write(`${line}\n`);
}

export function dryRunNote(run: Run): string {
  return run.apply ? '' : ' (dry run)';
}

export function attempt(run: Run, issue: number, step: () => void): void {
  try {
    step();
  } catch (error) {
    run.streams.err.write(`#${String(issue)} failed: ${String(error)}\n`);
    process.exitCode = 1;
  }
}

export function sayDeferred(run: Run, deferred: ReadonlySet<number>): void {
  if (deferred.size > 0) {
    const count = String(deferred.size);
    say(run, `${count} issues are left for a later run: ${run.writes.stopReason()}`);
  }
}
