import { mkdtemp, readFile, rm } from 'node:fs/promises';
import { connect, type Socket } from 'node:net';
import path from 'node:path';
import { runTemporaryFolder } from '../run-folder/run-folder.mts';
import { type Environment, definedEntries } from '../environment.mts';
import { valueOr } from '../../values/attempt/attempt.mts';
import { fieldOf, parseJson, textOf } from '../../values/readers.mts';

export const RUN_HOSTS_VARIABLE = 'NITPICKER_RUN_HOSTS';
/** The status a hosted script ends with when its work cannot share a process with other packages' work. */
export const RUN_ALONE_STATUS = 75;

export type RunHostRequest = {
  readonly script: string;
  readonly args: readonly string[];
  readonly cwd: string;
  readonly env: Environment;
  readonly timeoutMs: number;
};

export type RunHostAnswer = {
  readonly status: number | undefined;
  readonly signal: NodeJS.Signals | undefined;
  readonly stdout: string;
  readonly stderr: string;
};

type Reply = {
  readonly status: number | undefined;
  readonly signal: NodeJS.Signals | undefined;
  readonly stderr: string;
};

function isSignal(value: unknown): value is NodeJS.Signals {
  return typeof value === 'string' && /^SIG[A-Z0-9]+$/u.test(value);
}

function signalOf(value: unknown): NodeJS.Signals | undefined {
  const signal = fieldOf(value, 'signal');
  return isSignal(signal) ? signal : undefined;
}

function replyOf(line: string): Reply | undefined {
  const value: unknown = valueOr(() => parseJson(line), undefined);
  const status = fieldOf(value, 'status');
  if (value === undefined || (status !== undefined && typeof status !== 'number')) {
    return undefined;
  }
  return {
    status,
    signal: signalOf(value),
    stderr: textOf(fieldOf(value, 'stderr')),
  };
}

export function sendHostRequest(
  address: string,
  line: string,
  done: (reply: Reply | undefined) => void,
): Socket {
  const socket = connect(address);
  const received: string[] = [];
  socket.setEncoding('utf8');
  socket.on('connect', () => socket.write(`${line}\n`));
  socket.on('data', (chunk: string) => received.push(chunk));
  socket.on('close', () => done(replyOf(received.join('').trim())));
  return socket;
}

function exchange(address: string, line: string, timeoutMs: number): Promise<Reply | undefined> {
  return new Promise((resolve, reject) => {
    const socket = sendHostRequest(address, line, (reply) => {
      clearTimeout(timer);
      resolve(reply);
    });
    socket.once('error', reject);
    const timer = setTimeout(() => {
      resolve({
        status: undefined,
        signal: undefined,
        stderr: `the run's host gave no answer in ${String(timeoutMs)} ms`,
      });
      socket.destroy();
    }, timeoutMs);
  });
}

function isMissing(error: unknown): boolean {
  return error instanceof Error && 'code' in error && error.code === 'ENOENT';
}

async function writtenOutput(file: string): Promise<string> {
  try {
    return await readFile(file, 'utf8');
  } catch (error) {
    if (isMissing(error)) {
      return '';
    }
    throw new Error(`could not read the hosted task's output ${file}`, { cause: error });
  }
}

async function exchanged(
  address: string,
  line: string,
  timeoutMs: number,
): Promise<Reply | { readonly unreachable: unknown } | undefined> {
  try {
    return await exchange(address, line, timeoutMs);
  } catch (error) {
    return { unreachable: error };
  }
}

function runHostsAddress(environment: Environment): string | undefined {
  const address = environment[RUN_HOSTS_VARIABLE];
  return address === undefined || address === '' ? undefined : address;
}

/** Whether the run keeps hosts for its tools, which only a run of several packages does. */
export function hasRunHosts(environment: Environment): boolean {
  return runHostsAddress(environment) !== undefined;
}

/**
 * Runs a script's `hostedRun` on one of the run's long-lived hosts, which keep the modules they loaded for the
 * next package. Undefined when the run has no hosts or none answered: the caller starts its own process.
 */
export async function runOnRunHost(request: RunHostRequest): Promise<RunHostAnswer | undefined> {
  const address = runHostsAddress(request.env);
  if (address === undefined) {
    return undefined;
  }
  const folder = await mkdtemp(path.join(runTemporaryFolder(request.env), 'nitpicker-hosted-'));
  const stdoutFile = path.join(folder, 'stdout');
  try {
    const line = JSON.stringify({
      script: request.script,
      args: request.args,
      cwd: request.cwd,
      env: definedEntries(request.env),
      stdoutFile,
    });
    const reply = await exchanged(address, line, request.timeoutMs);
    if (reply === undefined || 'unreachable' in reply) {
      return undefined;
    }
    return { ...reply, stdout: await writtenOutput(stdoutFile) };
  } finally {
    await rm(folder, { recursive: true, force: true });
  }
}
