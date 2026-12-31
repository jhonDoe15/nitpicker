import { existsSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { TOOL_RUN_CEILING_MS } from '../../processes/deadlines.mts';
import { fieldOf, listOf, parseJson, textOf } from '../../values/readers.mts';
import { type EngineRun, type EngineStart, runEngineSync } from '../engine-run.mts';
import { pause, serving } from '../module/session/session-launch.mts';
import { BINARY_FILE, CHECKS_SESSION_VARIABLE, ready } from './protocol.mts';

const REQUEST_SUFFIX = 'project-checks.json';
const FIRST_POLL_MS = 2;
const LAST_POLL_MS = 25;
const LIVENESS_MS = 500;
const RUST_COMMAND = 'rust';
let requests = 0;

type Call = Parameters<EngineStart>[1];
type Files = { readonly steps: string; readonly out: string };

function filesOf([, , steps, , out]: readonly string[]): Files {
  return { steps: textOf(steps), out: textOf(out) };
}

function namesRust(line: string): boolean {
  return line !== '' && textOf(listOf(parseJson(line))[0]).startsWith(RUST_COMMAND);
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
  let wait = FIRST_POLL_MS;
  let checkAt = Date.now() + LIVENESS_MS;
  while (!existsSync(answer) && Date.now() < deadline) {
    if (Date.now() >= checkAt) {
      if (!serving(folder)) {
        break;
      }
      checkAt = Date.now() + LIVENESS_MS;
    }
    pause(wait);
    wait = Math.min(wait * 2, LAST_POLL_MS);
  }
  return existsSync(answer);
}

function served(folder: string, files: Files, call: Call): boolean {
  requests += 1;
  const id = `${String(process.pid)}-${String(requests)}-${String(Date.now())}`;
  const request = path.join(folder, `${id}.${REQUEST_SUFFIX}`);
  const answer = path.join(folder, `${id}.answer.json`);
  const crashes = call.environment['NITPICKER_ENGINE_CRASHES'];
  writeFileSync(`${request}.part`, JSON.stringify({ ...files, crashes }));
  renameSync(`${request}.part`, request);
  const deadline = Date.now() + (call.timeoutMs ?? TOOL_RUN_CEILING_MS);
  const isDone =
    answered(folder, answer, deadline) &&
    fieldOf(parseJson(readFileSync(answer, 'utf8')), 'status') === 'done';
  rmSync(answer, { force: true });
  rmSync(request, { force: true });
  return isDone;
}

function everyStepEnded(out: string): boolean {
  return readFileSync(out, 'utf8')
    .split('\n')
    .every((line) => line === '' || line === 'null');
}

function sharedRun(argumentList: readonly string[], call: Call): EngineRun | undefined {
  const files = filesOf(argumentList);
  const folder = sessionFolder(call);
  const isRust = readFileSync(files.steps, 'utf8').split('\n').some(namesRust);
  if (folder === undefined || isRust || !served(folder, files, call)) {
    return undefined;
  }
  return everyStepEnded(files.out) ? { status: 0, stdout: '', stderr: '' } : undefined;
}

export const sharedOrOwnRun: EngineStart = (argumentList, call) => {
  try {
    return sharedRun(argumentList, call) ?? runEngineSync(argumentList, call);
  } catch (error) {
    process.emitWarning(`engine session not used: ${String(error)}`);
    return runEngineSync(argumentList, call);
  }
};
