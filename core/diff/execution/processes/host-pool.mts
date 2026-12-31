import { type ChildProcess, spawn } from 'node:child_process';
import { EventEmitter } from 'node:events';
import { closeSync, fstatSync, openSync, readSync, rmSync, writeFileSync } from 'node:fs';
import { createInterface } from 'node:readline';
import { PassThrough } from 'node:stream';
import { fileURLToPath } from 'node:url';
import { checkoutModuleUrl } from '../../../../shared/paths/checkout-module.mts';
import { signalChildProcess, trackChild, untrackChild } from './children.mts';
import { type HostStatus, statusOf } from './host-status.mts';
import { RUN_ALONE_STATUS } from '../../../../shared/processes/run-hosts/run-host-client.mts';
import {
  type Keeping,
  type IdleHost,
  forgetIdleHost,
  shelveHost,
  takeIdleHost,
} from './idle-hosts.mts';

export { endIdleHosts } from './idle-hosts.mts';

export type RunningTask = {
  readonly events: EventEmitter;
  readonly stderr:
    | {
        readonly on: (event: 'data', listener: (chunk: Buffer) => void) => unknown;
      }
    | undefined;
  readonly signal: (signal: NodeJS.Signals) => unknown;
  readonly release: () => void;
};

export type HostedInvocation = {
  readonly command: string;
  readonly args: readonly string[];
  readonly cwd?: string | undefined;
  readonly env: NodeJS.ProcessEnv;
};

export type HostOptions = {
  readonly idleExitMs?: number;
  readonly pool?: Keeping | undefined;
  /** `any`: a host serves tasks of any folder, since each task names its folder and the host's own does not matter. */
  readonly folders?: 'own' | 'any';
};

type Settle = (
  status: number | undefined,
  signal: NodeJS.Signals | undefined,
  hostStderr: string,
) => void;

type Host = {
  readonly child: ChildProcess;
  readonly key: string;
  readonly stderr: Buffer[];
  current: Settle | undefined;
  retired: boolean;
  failed: ((error: Error) => void) | undefined;
  residentMegabytes: number;
  work: string;
  readonly doneWork: Set<string>;
  readonly idle: IdleHost;
};

const HOST_SCRIPT = fileURLToPath(
  checkoutModuleUrl(new URL('./analyzer-host.mjs', import.meta.url)),
);
const MAX_HOST_STDERR_BYTES = 1024 * 1024;
const MAX_TASK_STDERR_BYTES = 128 * 1024 * 1024;
const KIND_ARGUMENT = '--kind';
const STATUS_DESCRIPTOR = 3;
const IDLE_EXIT_MS = 1_000;
const KEEPING_STATUSES = new Set([0, RUN_ALONE_STATUS]);

const hosts = new WeakMap<IdleHost, Host>();

function hostKey({ command, cwd, env }: HostedInvocation, folders: 'own' | 'any'): string {
  return JSON.stringify([command, folders === 'any' ? '' : (cwd ?? ''), env['NODE_OPTIONS'] ?? '']);
}

function workOf([script = '', ...args]: readonly string[]): string {
  const kind = args.indexOf(KIND_ARGUMENT);
  return kind < 0 ? script : [script, ...args.slice(kind, kind + 2)].join(' ');
}

function handlesOf(child: ChildProcess): readonly unknown[] {
  return [child, ...child.stdio];
}

function setReferenced(host: Host, referenced: boolean): void {
  for (const handle of handlesOf(host.child)) {
    const method: unknown =
      typeof handle === 'object' && handle !== null
        ? Reflect.get(handle, referenced ? 'ref' : 'unref')
        : undefined;
    if (typeof method === 'function') {
      Reflect.apply(method, handle, []);
    }
  }
}

function takeHostStderr(host: Host): string {
  const text = Buffer.concat(host.stderr).toString('utf8');
  host.stderr.length = 0;
  return text;
}

function forget(host: Host): void {
  forgetIdleHost(host.idle);
  untrackChild(host.child);
}

function collectHostStderr(host: Host, chunk: Buffer): void {
  if (host.stderr.reduce((total, item) => total + item.length, 0) < MAX_HOST_STDERR_BYTES) {
    host.stderr.push(chunk);
  }
}

function noteWork({ work, doneWork }: Host, status: number | undefined): void {
  if (status === RUN_ALONE_STATUS) {
    doneWork.delete(work);
  } else {
    doneWork.add(work);
  }
}

function finishTask(host: Host, { status, megabytes, retire }: HostStatus): void {
  host.residentMegabytes = megabytes ?? host.residentMegabytes;
  const settle = host.current;
  host.current = undefined;
  const hostStderr = takeHostStderr(host);
  if (host.retired || retire || !KEEPING_STATUSES.has(status ?? -1)) {
    host.retired = true;
    host.child.stdin?.end();
  } else {
    noteWork(host, status);
    shelveHost(host.idle);
  }
  settle?.(status, undefined, hostStderr);
}

function hostOf(
  child: ChildProcess,
  key: string,
  { idleExitMs, pool }: Pick<Required<HostOptions>, 'idleExitMs' | 'pool'>,
): Host {
  const doneWork = new Set<string>();
  const host: Host = {
    child,
    key,
    stderr: [],
    current: undefined,
    retired: false,
    failed: undefined,
    residentMegabytes: 0,
    work: '',
    doneWork,
    idle: {
      pool,
      key,
      doneWork,
      idleExitMs,
      residentMegabytes: () => host.residentMegabytes,
      referenced: (referenced) => {
        setReferenced(host, referenced);
      },
      end: () => {
        host.child.stdin?.end();
      },
    },
  };
  hosts.set(host.idle, host);
  return host;
}

function startHost(
  invocation: HostedInvocation,
  key: string,
  { idleExitMs, folders, pool }: Required<HostOptions>,
): Host {
  const child = spawn(invocation.command, [HOST_SCRIPT], {
    cwd: folders === 'any' ? undefined : invocation.cwd,
    env: invocation.env,
    detached: process.platform !== 'win32',
    stdio: ['pipe', 'ignore', 'pipe', 'pipe'],
  });
  trackChild(child);
  const host = hostOf(child, key, { idleExitMs, pool });
  child.stdin?.on('error', () => undefined);
  child.stderr?.on('data', (chunk: Buffer) => {
    collectHostStderr(host, chunk);
  });
  const statusLines = new PassThrough();
  child.stdio[STATUS_DESCRIPTOR]?.pipe(statusLines);
  createInterface({ input: statusLines }).on('line', (line) => {
    finishTask(host, statusOf(line));
  });
  child.on('close', (status, signal) => {
    forget(host);
    signalChildProcess(child, 'SIGKILL');
    const settle = host.current;
    host.current = undefined;
    settle?.(status ?? undefined, signal ?? undefined, takeHostStderr(host));
  });
  child.on('error', (error) => {
    forget(host);
    host.failed?.(error);
  });
  return host;
}

function takeHost(
  invocation: HostedInvocation,
  { idleExitMs, folders, pool }: Required<HostOptions>,
): Host {
  const key = hostKey(invocation, folders);
  const work = workOf(invocation.args);
  const idle = takeIdleHost(key, work, pool);
  const host =
    (idle === undefined ? undefined : hosts.get(idle)) ??
    startHost(invocation, key, { idleExitMs, folders, pool });
  host.work = work;
  return host;
}

function isMissing(error: unknown): boolean {
  return error instanceof Error && Reflect.get(error, 'code') === 'ENOENT';
}

export function openedIfPresent(
  file: string,
  open: (file: string, flags: 'r') => number = openSync,
): number | undefined {
  try {
    return open(file, 'r');
  } catch (error) {
    if (isMissing(error)) {
      return undefined;
    }
    throw error;
  }
}

function readAndRemove(file: string): string {
  const descriptor = openedIfPresent(file);
  if (descriptor === undefined) {
    return '';
  }
  try {
    const buffer = Buffer.alloc(Math.min(fstatSync(descriptor).size, MAX_TASK_STDERR_BYTES));
    return buffer.subarray(0, readSync(descriptor, buffer)).toString('utf8');
  } finally {
    closeSync(descriptor);
    rmSync(file, { force: true });
  }
}

export function taskEvents(): { readonly events: EventEmitter; readonly stderr: EventEmitter } {
  return { events: new EventEmitter(), stderr: new EventEmitter() };
}

export function startHostedTask(
  invocation: HostedInvocation,
  stdoutFile: string,
  { idleExitMs = IDLE_EXIT_MS, folders = 'own', pool }: HostOptions = {},
): RunningTask {
  const stderrFile = `${stdoutFile}.stderr`;
  writeFileSync(stderrFile, '');
  const host = takeHost(invocation, { idleExitMs, folders, pool });
  const { events, stderr } = taskEvents();
  host.current = (status, signal, hostStderr) => {
    const text = `${readAndRemove(stderrFile)}${hostStderr}`;
    if (text !== '') {
      stderr.emit('data', Buffer.from(text));
    }
    events.emit('close', status, signal);
  };
  host.failed = (error) => {
    events.emit('error', error);
  };
  const request = {
    script: invocation.args[0],
    args: invocation.args.slice(1),
    cwd: invocation.cwd ?? process.cwd(),
    env: invocation.env,
    stdoutFile,
    stderrFile,
  };
  host.child.stdin?.write(`${JSON.stringify(request)}\n`);
  return {
    events,
    stderr,
    signal: (signal) => {
      host.retired = true;
      return signalChildProcess(host.child, signal);
    },
    release: () => undefined,
  };
}
