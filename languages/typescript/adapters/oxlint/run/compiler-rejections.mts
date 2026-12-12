import { isCompilerRejection } from '../oxlint-diagnostics.mts';
import type { LintResult } from '../plan/oxlint-shapes.mts';
import { type Trace, traceLines } from '../../../../../shared/engine/engine-rows.mts';

function rejectionLines(results: readonly LintResult[]): string[] {
  return results.flatMap(({ filePath, messages }) =>
    messages
      .filter(isCompilerRejection)
      .slice(0, 1)
      .map(({ message }) => `nitpicker: ${filePath} is not linted (TS): ${message}\n`),
  );
}

export function withRejectionsTraced(
  results: readonly LintResult[],
  trace: Trace | undefined,
): readonly LintResult[] {
  traceLines(trace, rejectionLines(results));
  return results;
}
