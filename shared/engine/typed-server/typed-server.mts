import { type ChildProcessWithoutNullStreams, spawn } from 'node:child_process';
import { mkdtemp, rm } from 'node:fs/promises';
import { type Server, type Socket, createServer } from 'node:net';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { findEngine } from '../engine-binary.mts';
import { fieldOf, parseJson } from '../../values/readers.mts';

export const TYPED_SERVER_VARIABLE = 'NITPICKER_TYPED_SERVER';
export const TYPED_CALL_LIMIT_MS = 20 * 60 * 1000;
const SWITCH_OFF = 'off';
const SERVE = 'typescript-typed-serve';
const STOP_GRACE_MS = 5000;

type Environment = Readonly<Record<string, string | undefined>>;

export type TypedServer = {
  readonly environment: Readonly<Record<string, string>>;
  readonly close: () => Promise<void>;
};

export type TypedServerOptions = {
  readonly binary?: string | undefined;
  readonly arguments?: readonly string[];
  readonly limitMs?: number;
};

type Job = { readonly socket: Socket; readonly line: string };

type Running = { readonly job: Job; readonly timer: NodeJS.Timeout };

type Engine = { readonly child: ChildProcessWithoutNullStreams; pending: string };

type State = {
  readonly queue: Job[];
  running: Running | undefined;
  engine: Engine | undefined;
  closed: boolean;
};

const NO_SERVER: TypedServer = { environment: {}, close: () => Promise.resolve() };

function answerLine(status: number, stderr: string): string {
  return JSON.stringify({ status, stderr });
}

function reply(socket: Socket, line: string): void {
  if (!socket.destroyed) {
    socket.end(`${line}\n`);
  }
}

function definedEntries(environment: Environment): Record<string, string> {
  return Object.fromEntries(
    Object.entries(environment).filter(
      (entry): entry is [string, string] => entry[1] !== undefined,
    ),
  );
}

type Served = {
  readonly state: State;
  readonly binary: string;
  readonly arguments: readonly string[];
  readonly environment: Environment;
  readonly limitMs: number;
};

function finish(served: Served, line: string | undefined): void {
  const { state } = served;
  const { running } = state;
  if (running === undefined) {
    return;
  }
  clearTimeout(running.timer);
  state.running = undefined;
  if (line === undefined) {
    running.job.socket.destroy();
  } else {
    reply(running.job.socket, line);
  }
  next(served);
}

function stopEngine(served: Served, line: string | undefined): void {
  const { state } = served;
  const { engine } = state;
  state.engine = undefined;
  engine?.child.kill();
  finish(served, line);
}

function isAnswer(line: string): boolean {
  try {
    return typeof fieldOf(parseJson(line), 'status') === 'number';
  } catch {
    return false;
  }
}

function readAnswers(served: Served, engine: Engine): (chunk: string) => void {
  return (chunk) => {
    const lines = `${engine.pending}${chunk}`.split('\n');
    engine.pending = lines.pop() ?? '';
    for (const line of lines) {
      if (served.state.engine !== engine) {
        return;
      }
      if (isAnswer(line)) {
        finish(served, line);
      } else {
        stopEngine(served, undefined);
      }
    }
  };
}

function spawned(served: Served): ChildProcessWithoutNullStreams | undefined {
  try {
    return spawn(served.binary, served.arguments, {
      env: definedEntries(served.environment),
      stdio: ['pipe', 'pipe', 'pipe'],
      windowsHide: true,
    });
  } catch {
    return undefined;
  }
}

function startedEngine(served: Served): Engine | undefined {
  const child = spawned(served);
  if (child === undefined) {
    return undefined;
  }
  const engine: Engine = { child, pending: '' };
  child.stdout.setEncoding('utf8');
  child.stdout.on('data', readAnswers(served, engine));
  child.stderr.resume();
  child.stdin.on('error', () => undefined);
  const ended = (): void => {
    if (served.state.engine === engine) {
      stopEngine(served, undefined);
    }
  };
  child.on('error', ended);
  child.on('exit', ended);
  return engine;
}

function next(served: Served): void {
  const { state } = served;
  if (state.running !== undefined || state.closed) {
    return;
  }
  const job = state.queue.shift();
  if (job === undefined) {
    return;
  }
  if (job.socket.destroyed) {
    next(served);
    return;
  }
  const engine = state.engine ?? startedEngine(served);
  if (engine === undefined) {
    job.socket.destroy();
    next(served);
    return;
  }
  state.engine = engine;
  const timer = setTimeout(() => {
    const limit = `the typed checks took longer than ${String(served.limitMs / 1000)} seconds`;
    stopEngine(served, answerLine(1, limit));
  }, served.limitMs);
  timer.unref();
  state.running = { job, timer };
  engine.child.stdin.write(`${job.line}\n`);
}

function leave(served: Served, socket: Socket): void {
  const { state } = served;
  if (state.running?.job.socket === socket) {
    stopEngine(served, undefined);
  }
}

function accept(served: Served, socket: Socket): void {
  let received = '';
  socket.setEncoding('utf8');
  socket.on('error', () => undefined);
  socket.on('close', () => {
    leave(served, socket);
  });
  socket.on('data', (chunk: string) => {
    received += chunk;
    const end = received.indexOf('\n');
    if (end < 0) {
      return;
    }
    socket.removeAllListeners('data');
    served.state.queue.push({ socket, line: received.slice(0, end) });
    next(served);
  });
}

async function serverAddress(): Promise<{ readonly address: string; readonly folder?: string }> {
  if (process.platform === 'win32') {
    const name = `nitpicker-typed-${String(process.pid)}-${String(Date.now())}`;
    return { address: path.join('\\\\?\\pipe', name) };
  }
  const folder = await mkdtemp(path.join(tmpdir(), 'nitpicker-ts-'));
  return { address: path.join(folder, 's'), folder };
}

function listening(server: Server, address: string): Promise<void> {
  return new Promise((resolve, reject) => {
    server.once('error', reject);
    server.listen(address, () => {
      server.off('error', reject);
      resolve();
    });
  });
}

function ended(engine: Engine | undefined): Promise<void> {
  if (engine === undefined || engine.child.exitCode !== null || engine.child.signalCode !== null) {
    return Promise.resolve();
  }
  const { child } = engine;
  return new Promise((resolve) => {
    const timer = setTimeout(() => {
      child.kill('SIGKILL');
    }, STOP_GRACE_MS);
    child.once('exit', () => {
      clearTimeout(timer);
      resolve();
    });
    child.stdin.end();
  });
}

async function removeFolder(folder: string | undefined): Promise<void> {
  if (folder !== undefined) {
    await rm(folder, { recursive: true, force: true });
  }
}

function closed(server: Server, sockets: ReadonlySet<Socket>): Promise<void> {
  for (const socket of sockets) {
    socket.destroy();
  }
  return new Promise((resolve) => {
    server.close(() => {
      resolve();
    });
  });
}

export async function startTypedServer(
  environment: Environment,
  options: TypedServerOptions = {},
): Promise<TypedServer> {
  const binary = options.binary ?? findEngine(environment);
  if (binary === undefined || environment[TYPED_SERVER_VARIABLE] === SWITCH_OFF) {
    return NO_SERVER;
  }
  const state: State = { queue: [], running: undefined, engine: undefined, closed: false };
  const served: Served = {
    state,
    binary,
    arguments: options.arguments ?? [SERVE],
    environment,
    limitMs: options.limitMs ?? TYPED_CALL_LIMIT_MS,
  };
  const sockets = new Set<Socket>();
  const server = createServer((socket) => {
    sockets.add(socket);
    socket.on('close', () => sockets.delete(socket));
    accept(served, socket);
  });
  const chosen = await serverAddress().catch(() => undefined);
  if (chosen === undefined) {
    return NO_SERVER;
  }
  const { address, folder } = chosen;
  try {
    await listening(server, address);
  } catch {
    await removeFolder(folder);
    return NO_SERVER;
  }
  server.unref();
  return {
    environment: { [TYPED_SERVER_VARIABLE]: address },
    close: async () => {
      state.closed = true;
      const { engine, running } = state;
      state.engine = undefined;
      if (running !== undefined) {
        clearTimeout(running.timer);
        engine?.child.kill();
      }
      await Promise.allSettled([ended(engine), closed(server, sockets), removeFolder(folder)]);
    },
  };
}
