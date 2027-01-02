import { randomUUID } from 'node:crypto';
import { existsSync, mkdtempSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { TOOL_RUN_CEILING_MS } from '../../processes/deadlines.mts';
import { runTemporaryFolder } from '../../processes/run-folder/run-folder.mts';
import { fieldOf, listOf, parseJson, textOf } from '../../values/readers.mts';
import { engineEnvironment } from '../engine-environment.config.mts';
import {
  engineLaunch,
  type EngineRun,
  type EngineStart,
  NOT_FINISHED,
  runEngineSync,
} from '../engine-run.mts';
import { serving, waitUntil } from '../module/session/session-launch.mts';
import { BINARY_FILE, CHECKS_SESSION_VARIABLE, ready } from './protocol.mts';

const REQUEST_SUFFIX = 'project-checks.json';
const LIVENESS_MS = 500;
const STEPS_COMMAND = 'project-checks';
const RUST_COMMAND = 'rust';
const LINE_END = /\r\n|\r|\n/;
const OUT_FLAG = '--out';
const RUN_AS_STEP: ReadonlySet<string> = new Set([
  'condition-rules',
  'files-with-words',
  'settled-files',
  'typescript-convention-evidence',
  'typescript-loaded-folders',
  'typescript-loaded-packages',
  'typescript-renamed',
]);

type Call = Parameters<EngineStart>[1];
type Files = { readonly steps: string; readonly out: string };
type Waiting = () => EngineRun | undefined;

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

function sessionFolder({ environment = engineEnvironment(), binary }: Call): string | undefined {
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

/** Hands the steps to the session at once; the returned wait says how they ended. */
function submitted(folder: string, files: Files, call: Call): Waiting {
  const id = randomUUID();
  const request = path.join(folder, `${id}.${REQUEST_SUFFIX}`);
  const answer = path.join(folder, `${id}.answer.json`);
  const environment = call.environment ?? engineEnvironment();
  const crashes = environment['NITPICKER_ENGINE_CRASHES'];
  writeFileSync(`${request}.part`, JSON.stringify({ ...files, crashes }));
  renameSync(`${request}.part`, request);
  const deadline = Date.now() + (call.timeoutMs ?? TOOL_RUN_CEILING_MS);
  return () => {
    answered(folder, answer, deadline);
    const outcome = outcomeOf(answer, deadline);
    rmSync(answer, { force: true });
    rmSync(request, { force: true });
    if (outcome === 'late') {
      return { status: undefined, stdout: '', stderr: NOT_FINISHED };
    }
    const isDone = outcome === 'done' && linesOf(files.out).every((line) => line === 'null');
    return isDone ? { status: 0, stdout: '', stderr: '' } : undefined;
  };
}

function submittedSteps(argumentList: readonly string[], call: Call): Waiting | undefined {
  const files = filesOf(argumentList);
  const folder = sessionFolder(call);
  return folder === undefined || linesOf(files.steps).some(namesRust)
    ? undefined
    : submitted(folder, files, call);
}

/** A single command as the only step of a request, for the commands that answer into a file. */
function submittedCommand(argumentList: readonly string[], call: Call): Waiting | undefined {
  const [command = ''] = argumentList;
  const isStep = RUN_AS_STEP.has(command) && argumentList.includes(OUT_FLAG);
  const folder = isStep ? sessionFolder(call) : undefined;
  if (folder === undefined) {
    return undefined;
  }
  const work = mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-step-'));
  const files = { steps: path.join(work, 'steps'), out: path.join(work, 'ended') };
  writeFileSync(files.steps, `${JSON.stringify(argumentList)}\n`);
  const wait = submitted(folder, files, call);
  return () => {
    try {
      return wait();
    } finally {
      rmSync(work, { recursive: true, force: true });
    }
  };
}

function notUsed(error: unknown): undefined {
  process.emitWarning(`engine session not used: ${String(error)}`);
}

function inSession(argumentList: readonly string[], call: Call): Waiting | undefined {
  try {
    const submit = argumentList[0] === STEPS_COMMAND ? submittedSteps : submittedCommand;
    const wait = submit(argumentList, call);
    return (
      wait &&
      (() => {
        try {
          return wait();
        } catch (error) {
          return notUsed(error);
        }
      })
    );
  } catch (error) {
    return notUsed(error);
  }
}

export function sharedOrOwnRun(argumentList: readonly string[], call: Call): EngineRun {
  return inSession(argumentList, call)?.() ?? runEngineSync(argumentList, call);
}

/** `engineLaunch` for calls that the run's session may answer. Both kinds of call run beside the caller there. */
export function sharedLaunch(mode: 'detached' | 'blocking'): ReturnType<typeof engineLaunch> {
  const own = engineLaunch({}, mode);
  return (argumentList, options) => {
    const wait = inSession(argumentList, options);
    return wait === undefined
      ? own(argumentList, options)
      : () => wait() ?? runEngineSync(argumentList, options);
  };
}
