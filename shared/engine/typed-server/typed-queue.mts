import { type ChildProcessWithoutNullStreams, spawn } from 'node:child_process';
import type { Socket } from 'node:net';
import type { Environment } from '../../processes/environment.mts';
import { fieldOf, parseJson } from '../../values/readers.mts';

type Job = { readonly socket: Socket; readonly line: string };

type Running = { readonly job: Job; readonly timer: NodeJS.Timeout };

export type Engine = { readonly child: ChildProcessWithoutNullStreams; pending: string };

export type State = {
  queue: readonly Job[];
  running: Running | undefined;
  engine: Engine | undefined;
  closed: boolean;
  idle?: NodeJS.Timeout | undefined;
};

export type Served = {
  readonly state: State;
  readonly binary: string;
  readonly arguments: readonly string[];
  readonly environment: Environment;
  readonly limitMs: number;
  readonly idleMs: number;
};

const IDLE_LINE = JSON.stringify({ idle: true });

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
  } catch (error) {
    if (error instanceof SyntaxError) {
      return false;
    }
    throw error;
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

function stopIfCurrent(served: Served, engine: Engine): void {
  if (served.state.engine === engine) {
    stopEngine(served, undefined);
  }
}

function startedEngine(served: Served): Engine {
  const child = spawn(served.binary, served.arguments, {
    env: definedEntries(served.environment),
    stdio: ['pipe', 'pipe', 'pipe'],
    windowsHide: true,
  });
  const engine: Engine = { child, pending: '' };
  child.stdout.setEncoding('utf8');
  child.stdout.on('data', readAnswers(served, engine));
  child.stderr.resume();
  child.stdin.on('error', () => undefined);
  child.on('error', () => {
    stopIfCurrent(served, engine);
  });
  child.on('exit', () => {
    stopIfCurrent(served, engine);
  });
  return engine;
}

function takeLiveJob(state: State): Job | undefined {
  const index = state.queue.findIndex(({ socket }) => !socket.destroyed);
  const job = state.queue[index];
  state.queue = index < 0 ? [] : state.queue.slice(index + 1);
  return job;
}

function enqueue(state: State, job: Job): void {
  state.queue = [...state.queue, job];
}

function limitTimer(served: Served): NodeJS.Timeout {
  const timer = setTimeout(() => {
    const limit = `the typed checks took longer than ${String(served.limitMs / 1000)} seconds`;
    stopEngine(served, answerLine(1, limit));
  }, served.limitMs);
  timer.unref();
  return timer;
}

export function stopIdleTimer(state: State): void {
  clearTimeout(state.idle);
  state.idle = undefined;
}

function freeWhenIdle(served: Served): void {
  const { state } = served;
  const { engine } = state;
  if (engine === undefined) {
    return;
  }
  state.idle = setTimeout(() => {
    state.idle = undefined;
    if (state.engine === engine && state.running === undefined && !state.closed) {
      engine.child.stdin.write(`${IDLE_LINE}\n`);
    }
  }, served.idleMs);
  state.idle.unref();
}

function next(served: Served): void {
  const { state } = served;
  if (state.running !== undefined || state.closed) {
    return;
  }
  stopIdleTimer(state);
  const job = takeLiveJob(state);
  if (job === undefined) {
    freeWhenIdle(served);
    return;
  }
  const engine = state.engine ?? startedEngine(served);
  state.engine = engine;
  state.running = { job, timer: limitTimer(served) };
  engine.child.stdin.write(`${job.line}\n`);
}

function leave(served: Served, socket: Socket): void {
  if (served.state.running?.job.socket === socket) {
    stopEngine(served, undefined);
  }
}

/** Queues the first line a caller sends and answers it once the shared engine has run it. */
export function accept(served: Served, socket: Socket): void {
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
    enqueue(served.state, { socket, line: received.slice(0, end) });
    next(served);
  });
}
