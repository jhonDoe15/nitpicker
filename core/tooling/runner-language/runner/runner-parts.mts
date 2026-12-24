import { mkdtempSync, rmSync } from 'node:fs';
import path from 'node:path';
import { runTemporaryFolder } from '../../../../shared/processes/run-folder/run-folder.mts';
import { trackTemporaryPath, untrackTemporaryPath } from '../../temporary-files.mts';

type PartFailure = { readonly rule: string; readonly message: string };

type ToolErrorRow = {
  readonly tool: string;
  readonly rule: string;
  readonly path: '.';
  readonly identity: string;
  readonly message: string;
  readonly classification: 'tool-error';
};

export function toolErrorRow({ rule, message }: PartFailure, tool: string): ToolErrorRow {
  return { tool, rule, path: '.', identity: rule, message, classification: 'tool-error' };
}

export function withReportRoot<Result>(
  language: string,
  step: (reportRoot: string) => Result,
): Result {
  const reportRoot = mkdtempSync(path.join(runTemporaryFolder(), `nitpicker-${language}-`));
  trackTemporaryPath(reportRoot);
  try {
    return step(reportRoot);
  } finally {
    rmSync(reportRoot, { recursive: true, force: true });
    untrackTemporaryPath(reportRoot);
  }
}

export function splitRunnerOptions(
  runnerArguments: readonly string[],
  ownOptions: readonly string[],
): { readonly own: ReadonlyMap<string, string | undefined>; readonly shared: string[] } {
  const own = new Map<string, string | undefined>();
  const shared: string[] = [];
  const remaining = runnerArguments.values();
  for (const argument of remaining) {
    if (ownOptions.includes(argument)) {
      const next = remaining.next();
      own.set(argument, next.done === true ? undefined : next.value);
    } else {
      shared.push(argument);
    }
  }
  return { own, shared };
}
