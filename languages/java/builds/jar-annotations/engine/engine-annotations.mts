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

export type EngineAnnotationOptions = EngineHooks & {
  readonly environment?: EngineEnvironment;
};

function asked(
  jars: readonly string[],
  {
    binary,
    environment,
    run,
  }: { binary: string; environment: EngineEnvironment; run: EngineStart },
): { readonly facts: unknown; readonly failure?: string } {
  const scratch = mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-jar-annotations-'));
  const list = path.join(scratch, 'jars.txt');
  const out = path.join(scratch, 'annotations.json');
  try {
    writeFileSync(list, jars.map((jar) => `${jar}\n`).join(''));
    const { status, stderr } = run(['java-jar-annotations', '--jars', list, '--out', out], {
      binary,
      environment,
      timeoutMs: TOOL_RUN_CEILING_MS,
    });
    return status === 0
      ? { facts: valueOr(() => parseJson(readFileSync(out, 'utf8')), undefined) }
      : { facts: undefined, failure: stderr.trim() || `exit status ${String(status)}` };
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
}

export function annotationsFromEngine(
  jars: readonly string[],
  {
    environment = process.env,
    run = runEngineSync,
    log = process.stderr,
  }: EngineAnnotationOptions = {},
): ReadonlyMap<string, unknown> {
  const binary = jars.length === 0 ? undefined : findEngine(environment);
  if (binary === undefined) {
    return new Map();
  }
  const { facts, failure } = asked(jars, { binary, environment, run });
  if (failure !== undefined) {
    log.write(`nitpicker: the engine did not read the jar annotations, Node does: ${failure}\n`);
  }
  return new Map(Object.entries(objectOf(facts) ?? {}));
}
