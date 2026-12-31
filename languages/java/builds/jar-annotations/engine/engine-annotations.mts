import { appendFileSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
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

export type EngineList = {
  readonly command: string;
  readonly flag: string;
  readonly items: readonly string[];
  readonly unread: string;
};

function asked(
  { command, flag, items }: EngineList,
  {
    binary,
    environment,
    run,
  }: { binary: string; environment: EngineEnvironment; run: EngineStart },
): { readonly answer: unknown; readonly failure?: string } {
  const scratch = mkdtempSync(path.join(runTemporaryFolder(), `nitpicker-${command}-`));
  const list = path.join(scratch, 'list.txt');
  const out = path.join(scratch, 'answer.json');
  try {
    writeFileSync(list, '');
    for (const item of items) {
      appendFileSync(list, `${item}\n`);
    }
    const { status, stderr } = run([command, flag, list, '--out', out], {
      binary,
      environment,
      timeoutMs: TOOL_RUN_CEILING_MS,
    });
    return status === 0
      ? { answer: valueOr(() => parseJson(readFileSync(out, 'utf8')), undefined) }
      : { answer: undefined, failure: stderr.trim() || `exit status ${String(status)}` };
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
}

export function answeredByEngine(
  request: EngineList,
  {
    environment = process.env,
    run = runEngineSync,
    log = process.stderr,
  }: EngineAnnotationOptions = {},
): ReadonlyMap<string, unknown> {
  const binary = request.items.length === 0 ? undefined : findEngine(environment);
  if (binary === undefined) {
    return new Map();
  }
  const { answer, failure } = asked(request, { binary, environment, run });
  if (failure !== undefined) {
    log.write(`nitpicker: the engine did not read ${request.unread}, Node does: ${failure}\n`);
  }
  return new Map(Object.entries(objectOf(answer) ?? {}));
}

export function annotationsFromEngine(
  jars: readonly string[],
  hooks?: EngineAnnotationOptions,
): ReadonlyMap<string, unknown> {
  const request = { command: 'java-jar-annotations', flag: '--jars', items: jars };
  return answeredByEngine({ ...request, unread: 'the jar annotations' }, hooks);
}
