import { existsSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { TOOL_RUN_CEILING_MS } from '../../processes/deadlines.mts';
import { fieldOf, listOf, parseJson, textOf } from '../../values/readers.mts';
import { type EngineRun, type EngineStart, NOT_FINISHED, runEngineSync } from '../engine-run.mts';
import { serving, waitUntil } from '../module/session/session-launch.mts';
import { BINARY_FILE, CHECKS_SESSION_VARIABLE, ready } from './protocol.mts';

const REQUEST_SUFFIX = 'project-checks.json';
const LIVENESS_MS = 500;
const RUST_COMMAND = 'rust';
const LINE_END = /\r\n|\r|\n/;
const sent = { requests: 0 };

type Call = Parameters<EngineStart>[1];
type Files = { readonly steps: string; readonly out: string };

function linesOf(file: string): readonly string[] {
  return readFileSync(file, 'utf8')
    .split(LINE_END)
    .filter((line) => line !== '');
}

function filesOf([, , steps, , out]: readonly string[]): Files {
  return { steps: textOf(steps), out: textOf(out) };
}

function namesRust(line: string): boolean {
  return textOf(listOf(parseJson(line))[0]).startsWith(RUST_COMMAND);
}

function sessionFolder({ environment, binary }: Call): string | undefined {
  const folder = environment[CHECKS_SESSION_VARIABLE];
  if (folder === undefined || folder === '' || !existsSync(path.join(folder, BINARY_FILE))) {
    return undefined;
  }
  return readFileSync(path.join(folder, BINARY_FILE), 'utf8') === binary && ready(folder)
    ? folder
    : undefined;
}

function answered(folder: string, answer: string, deadline: number): boolean {
  const gaveUp = { checkAt: Date.now() + LIVENESS_MS, gone: false };
  return (
    waitUntil(() => {
      if (Date.now() >= gaveUp.checkAt) {
        gaveUp.gone = !serving(folder);
        gaveUp.checkAt = Date.now() + LIVENESS_MS;
      }
      return gaveUp.gone || existsSync(answer);
    }, deadline - Date.now()) && existsSync(answer)
  );
}

type Outcome = 'done' | 'refused' | 'late';

function outcomeOf(answer: string, deadline: number): Outcome {
  if (!existsSync(answer)) {
    return Date.now() < deadline ? 'refused' : 'late';
  }
  return fieldOf(parseJson(readFileSync(answer, 'utf8')), 'status') === 'done' ? 'done' : 'refused';
}

function served(folder: string, files: Files, call: Call): Outcome {
  sent.requests += 1;
  const id = `${String(process.pid)}-${String(sent.requests)}-${String(Date.now())}`;
  const request = path.join(folder, `${id}.${REQUEST_SUFFIX}`);
  const answer = path.join(folder, `${id}.answer.json`);
  const crashes = call.environment['NITPICKER_ENGINE_CRASHES'];
  writeFileSync(`${request}.part`, JSON.stringify({ ...files, crashes }));
  renameSync(`${request}.part`, request);
  const deadline = Date.now() + (call.timeoutMs ?? TOOL_RUN_CEILING_MS);
  answered(folder, answer, deadline);
  const outcome = outcomeOf(answer, deadline);
  rmSync(answer, { force: true });
  rmSync(request, { force: true });
  return outcome;
}

function sharedRun(argumentList: readonly string[], call: Call): EngineRun | undefined {
  const files = filesOf(argumentList);
  const folder = sessionFolder(call);
  if (folder === undefined || linesOf(files.steps).some(namesRust)) {
    return undefined;
  }
  const outcome = served(folder, files, call);
  if (outcome === 'late') {
    return { status: undefined, stdout: '', stderr: NOT_FINISHED };
  }
  const isDone = outcome === 'done' && linesOf(files.out).every((line) => line === 'null');
  return isDone ? { status: 0, stdout: '', stderr: '' } : undefined;
}

export function sharedOrOwnRun(argumentList: readonly string[], call: Call): EngineRun {
  try {
    return sharedRun(argumentList, call) ?? runEngineSync(argumentList, call);
  } catch (error) {
    process.emitWarning(`engine session not used: ${String(error)}`);
    return runEngineSync(argumentList, call);
  }
}
