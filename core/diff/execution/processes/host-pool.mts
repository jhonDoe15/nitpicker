import { type ChildProcess, spawn } from 'node:child_process';
import { EventEmitter } from 'node:events';
import { closeSync, fstatSync, openSync, readSync, rmSync, writeFileSync } from 'node:fs';
import { createInterface } from 'node:readline';
import { fileURLToPath } from 'node:url';
import { checkoutModuleUrl } from '../../../../shared/paths/checkout-module.mts';
import { signalChildProcess, trackChild, untrackChild } from './children.mts';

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
  idleTimer: NodeJS.Timeout | undefined;
};

const HOST_SCRIPT = fileURLToPath(
  checkoutModuleUrl(new URL('./analyzer-host.mjs', import.meta.url)),
);
const MAX_HOST_STDERR_BYTES = 1024 * 1024;
const MAX_TASK_STDERR_BYTES = 128 * 1024 * 1024;
const STATUS_DESCRIPTOR = 3;
const IDLE_EXIT_MS = 1_000;

const idleHosts = new Map<string, Host[]>();

function hostKey({ command, cwd, env }: HostedInvocation): string {
  return JSON.stringify([command, cwd ?? '', env['NODE_OPTIONS'] ?? '']);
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

function removeIdle(host: Host): void {
  idleHosts.set(
    host.key,
    (idleHosts.get(host.key) ?? []).filter((idle) => idle !== host),
  );
}

function endHost(host: Host): void {
  removeIdle(host);
  host.child.stdin?.end();
}

function takeHostStderr(host: Host): string {
  const text = Buffer.concat(host.stderr).toString('utf8');
  host.stderr.length = 0;
  return text;
}

function makeIdle(host: Host): void {
  setReferenced(host, false);
  idleHosts.set(host.key, [...(idleHosts.get(host.key) ?? []), host]);
  host.idleTimer = setTimeout(() => {
    endHost(host);
  }, IDLE_EXIT_MS);
  host.idleTimer.unref();
}

function forget(host: Host): void {
  removeIdle(host);
  untrackChild(host.child);
}

function collectHostStderr(host: Host, chunk: Buffer): void {
  if (host.stderr.reduce((total, item) => total + item.length, 0) < MAX_HOST_STDERR_BYTES) {
    host.stderr.push(chunk);
  }
}

const STATUS_LINE = /^\{"status":(\d+)\}$/u;

function statusOf(line: string): number | undefined {
  const digits = STATUS_LINE.exec(line)?.[1];
  return digits === undefined ? undefined : Number(digits);
}

function finishTask(host: Host, status: number | undefined): void {
  const settle = host.current;
  host.current = undefined;
  const hostStderr = takeHostStderr(host);
  if (host.retired || status !== 0) {
    host.retired = true;
    host.child.stdin?.end();
  } else {
    makeIdle(host);
  }
  settle?.(status, undefined, hostStderr);
}

function startHost(invocation: HostedInvocation, key: string): Host {
  const child = spawn(invocation.command, [HOST_SCRIPT], {
    cwd: invocation.cwd,
    env: invocation.env,
    detached: process.platform !== 'win32',
    stdio: ['pipe', 'ignore', 'pipe', 'pipe'],
  });
  trackChild(child);
  const host: Host = {
    child,
    key,
    stderr: [],
    current: undefined,
    retired: false,
    failed: undefined,
    idleTimer: undefined,
  };
  child.stdin?.on('error', () => undefined);
  child.stderr?.on('data', (chunk: Buffer) => {
    collectHostStderr(host, chunk);
  });
  const statusStream = child.stdio[STATUS_DESCRIPTOR];
  if (statusStream !== null && statusStream !== undefined && 'read' in statusStream) {
    createInterface({ input: statusStream }).on('line', (line) => {
      finishTask(host, statusOf(line));
    });
  }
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

function takeHost(invocation: HostedInvocation): Host {
  const key = hostKey(invocation);
  const [idle, ...rest] = idleHosts.get(key) ?? [];
  if (idle === undefined) {
    return startHost(invocation, key);
  }
  idleHosts.set(key, rest);
  clearTimeout(idle.idleTimer);
  setReferenced(idle, true);
  return idle;
}

function readAndRemove(file: string): string {
  const descriptor = openSync(file, 'r');
  try {
    const buffer = Buffer.alloc(Math.min(fstatSync(descriptor).size, MAX_TASK_STDERR_BYTES));
    return buffer.subarray(0, readSync(descriptor, buffer)).toString('utf8');
  } finally {
    closeSync(descriptor);
    rmSync(file, { force: true });
  }
}

export function startHostedTask(invocation: HostedInvocation, stdoutFile: string): RunningTask {
  const host = takeHost(invocation);
  const stderrFile = `${stdoutFile}.stderr`;
  writeFileSync(stderrFile, '');
  const events = new EventEmitter();
  const stderr = new EventEmitter();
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
