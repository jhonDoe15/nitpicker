import path from 'node:path';
import { isCompilerRejection } from '../oxlint-diagnostics.mts';
import { type LintResult, lintResultsOf } from '../plan/oxlint-shapes.mts';
import { type Trace, traceLines } from '../../../../../shared/engine/engine-rows.mts';

export type FileLinter = (patterns: readonly string[]) => Promise<unknown>;

function isRejected(result: LintResult): boolean {
  return result.messages.some(isCompilerRejection);
}

function rejectionLines(results: readonly LintResult[]): string[] {
  return results.flatMap(({ filePath, messages }) =>
    messages
      .filter(isCompilerRejection)
      .slice(0, 1)
      .map(({ message }) => `nitpicker: ${filePath} falls back to ESLint (TS): ${message}\n`),
  );
}

export async function withRejectedFilesRelinted(
  results: readonly LintResult[],
  {
    projectRoot,
    lintFiles,
    trace,
  }: {
    readonly projectRoot: string;
    readonly lintFiles: FileLinter;
    readonly trace?: Trace | undefined;
  },
): Promise<LintResult[]> {
  const rejected = new Set(results.filter(isRejected).map(({ filePath }) => filePath));
  if (rejected.size === 0) {
    return [...results];
  }
  traceLines(trace, rejectionLines(results));
  const patterns = [...rejected].map((file) =>
    path.relative(projectRoot, file).replaceAll('\\', '/'),
  );
  const relinted = lintResultsOf(await lintFiles(patterns.toSorted()));
  return [...results.filter(({ filePath }) => !rejected.has(filePath)), ...relinted].toSorted(
    (left, right) => left.filePath.localeCompare(right.filePath),
  );
}
