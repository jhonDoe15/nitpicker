import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { runTemporaryFolder } from '../../../../../shared/processes/run-folder/run-folder.mts';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import {
  runEngineSync,
  type EngineEnvironment,
  type EngineHooks,
  type EngineStart,
} from '../../../../../shared/engine/engine-run.mts';
import { TOOL_RUN_CEILING_MS } from '../../../../../shared/processes/deadlines.mts';
import { valueOr } from '../../../../../shared/values/attempt/attempt.mts';
import { objectOf, parseJson } from '../../../../../shared/values/readers.mts';

export type EngineUsageOptions = EngineHooks & {
  readonly environment?: EngineEnvironment;
};

export type DependencyUsage = ReadonlyMap<string, readonly boolean[]>;

function asked(
  reports: readonly string[],
  {
    binary,
    environment,
    run,
  }: { binary: string; environment: EngineEnvironment; run: EngineStart },
): { readonly used: unknown; readonly failure?: string } {
  const scratch = mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-class-usage-'));
  const list = path.join(scratch, 'reports.txt');
  const out = path.join(scratch, 'usage.json');
  try {
    writeFileSync(list, reports.map((report) => `${report}\n`).join(''));
    const { status, stderr } = run(['java-class-usage', '--reports', list, '--out', out], {
      binary,
      environment,
      timeoutMs: TOOL_RUN_CEILING_MS,
    });
    return status === 0
      ? { used: valueOr(() => parseJson(readFileSync(out, 'utf8')), undefined) }
      : { used: undefined, failure: stderr.trim() || `exit status ${String(status)}` };
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
}

export function usageFromEngine(
  reports: readonly string[],
  { environment = process.env, run = runEngineSync, log = process.stderr }: EngineUsageOptions = {},
): DependencyUsage {
  const binary = reports.length === 0 ? undefined : findEngine(environment);
  if (binary === undefined) {
    return new Map();
  }
  const { used, failure } = asked(reports, { binary, environment, run });
  if (failure !== undefined) {
    log.write(`nitpicker: the engine did not read the class usage, Node does: ${failure}\n`);
  }
  const lists = Object.entries(objectOf(used) ?? {}).flatMap(([report, flags]) =>
    Array.isArray(flags) ? [[report, flags.map((flag) => flag === true)] as const] : [],
  );
  return new Map(lists);
}
