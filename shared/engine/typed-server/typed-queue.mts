import { type ChildProcessWithoutNullStreams, spawn } from 'node:child_process';
import type { Socket } from 'node:net';
import { type Environment, definedEntries } from '../../processes/environment.mts';
import type { Semaphore } from '../../processes/memory/memory-lease.mts';
import { valueOr } from '../../values/attempt/attempt.mts';
import { noRelease } from '../../values/no-ops/no-ops.mts';
import { fieldOf, parseJson } from '../../values/readers.mts';
import { type Job, numbered, takeLiveJob } from './typed-jobs.mts';
import type { Reservation } from './size/reservation.mts';
import { type Measure, watchSize } from './size/size-watch.mts';

type Running = {
  readonly job: Job;
  readonly timer: NodeJS.Timeout;
  readonly release: () => void;
  readonly megabytes: number;
};

export type Engine = {
  readonly child: ChildProcessWithoutNullStreams;
  pending: string;
  readonly release: () => void;
};

export type State = {
  queue: readonly Job[];
  readonly running: Map<number, Running>;
  engine: Engine | undefined;
  closed: boolean;
  lastId: number;
  asking: AbortController | undefined;
};

export type Room = {
  readonly calls: number;
  readonly memory?: Semaphore | undefined;
  readonly megabytes: number;
};

export type Served = {
  readonly state: State;
  readonly binary: string;
  readonly arguments: readonly string[];
  readonly environment: Environment;
  readonly limitMs: number;
  readonly reserve?: (() => Reservation) | undefined;
  readonly measure?: Measure | undefined;
  readonly sampleMs: number;
  readonly room: Room;
};

export function emptyState(): State {
  return {
    queue: [],
    running: new Map(),
    engine: undefined,
    closed: false,
    lastId: 0,
    asking: undefined,
  };
}

function answerLine(status: number, stderr: string): string {
  return JSON.stringify({ status, stderr });
}

function reply(socket: Socket, line: string): void {
  socket.end(`${line}\n`);
}

function finish(served: Served, id: number, line: string | undefined): void {
  const running = served.state.running.get(id);
  if (running === undefined) {
    return;
  }
  clearTimeout(running.timer);
  running.release();
  served.state.running.delete(id);
  if (line === undefined) {
    running.job.socket.destroy();
  } else {
    reply(running.job.socket, line);
  }
}

export function withdrawAsking(state: State): void {
  state.asking?.abort();
  state.asking = undefined;
}

function stopEngine(served: Served, timedOut: number | undefined, line: string | undefined): void {
  const { state } = served;
  const { engine } = state;
  state.engine = undefined;
  engine?.child.kill();
  for (const id of [...state.running.keys()]) {
    finish(served, id, id === timedOut ? line : undefined);
  }
  next(served);
}

function answeredId(line: string): number | undefined {
  const answer = valueOr(() => parseJson(line), undefined);
  const id = fieldOf(answer, 'id');
  return typeof fieldOf(answer, 'status') === 'number' && typeof id === 'number' ? id : undefined;
}

function readAnswers(served: Served, engine: Engine): (chunk: string) => void {
  return (chunk) => {
    const end = chunk.lastIndexOf('\n');
    if (end < 0) {
      engine.pending += chunk;
      return;
    }
    const lines = `${engine.pending}${chunk.slice(0, end)}`.split('\n');
    engine.pending = chunk.slice(end + 1);
    for (const line of lines) {
      if (served.state.engine !== engine) {
        return;
      }
      const id = answeredId(line);
      if (id === undefined || !served.state.running.has(id)) {
        stopEngine(served, undefined, undefined);
        return;
      }
      finish(served, id, line);
      next(served);
    }
  };
}

function stopIfCurrent(served: Served, engine: Engine): void {
  if (served.state.engine === engine) {
    stopEngine(served, undefined, undefined);
  }
}

function heldByCalls({ running }: State): number {
  return [...running.values()].reduce((sum, { megabytes }) => sum + megabytes, 0);
}

function reserved(served: Served, pid: number | undefined): () => void {
  const reservation = served.reserve?.();
  if (reservation === undefined) {
    return noRelease;
  }
  const { measure } = served;
  return measure === undefined
    ? reservation.release
    : watchSize({
        pid,
        reservation,
        measure,
        everyMs: served.sampleMs,
        heldByCalls: () => heldByCalls(served.state),
      });
}

function startedEngine(served: Served): Engine {
  const child = spawn(served.binary, served.arguments, {
    env: definedEntries(served.environment),
    stdio: ['pipe', 'pipe', 'pipe'],
    windowsHide: true,
  });
  const engine: Engine = { child, pending: '', release: reserved(served, child.pid) };
  child.stdout.setEncoding('utf8');
  child.stdout.on('data', readAnswers(served, engine));
  child.stderr.resume();
  child.stdin.on('error', () => undefined);
  child.on('error', () => {
    engine.release();
    stopIfCurrent(served, engine);
  });
  child.on('exit', () => {
    engine.release();
    stopIfCurrent(served, engine);
  });
  return engine;
}

function enqueue(state: State, job: Job): void {
  state.queue = [...state.queue, job];
}

function limitTimer(served: Served, id: number): NodeJS.Timeout {
  const timer = setTimeout(() => {
    const limit = `the typed checks took longer than ${String(served.limitMs / 1000)} seconds`;
    stopEngine(served, id, answerLine(1, limit));
  }, served.limitMs);
  timer.unref();
  return timer;
}

type Lease = { readonly release: () => void; readonly megabytes: number };

function dispatch(served: Served, job: Job, { release, megabytes }: Lease): void {
  const { state } = served;
  const line = numbered(job.line, state.lastId + 1);
  if (line === undefined) {
    release();
    reply(job.socket, answerLine(2, 'a typed job is a JSON object'));
    return;
  }
  state.lastId += 1;
  const engine = state.engine ?? startedEngine(served);
  state.engine = engine;
  state.running.set(state.lastId, {
    job,
    timer: limitTimer(served, state.lastId),
    release,
    megabytes,
  });
  engine.child.stdin.write(`${line}\n`);
}

function hasLiveJob(state: State): boolean {
  return state.queue.some(({ socket }) => !socket.destroyed);
}

function granted(served: Served, asking: AbortController, release: () => void): void {
  const { state } = served;
  if (state.asking === asking) {
    state.asking = undefined;
  }
  const job =
    asking.signal.aborted || state.closed || state.running.size >= served.room.calls
      ? undefined
      : takeLiveJob(state);
  if (job === undefined) {
    release();
  } else {
    dispatch(served, job, { release, megabytes: served.room.megabytes });
  }
  next(served);
}

function askForRoom(served: Served, memory: Semaphore): void {
  const { state } = served;
  if (state.asking !== undefined) {
    return;
  }
  const asking = new AbortController();
  state.asking = asking;
  memory.acquire(served.room.megabytes, asking.signal).then(
    (release) => {
      granted(served, asking, release);
    },
    () => {
      if (state.asking === asking) {
        state.asking = undefined;
      }
    },
  );
}

function next(served: Served): void {
  const { state, room } = served;
  while (!state.closed && state.running.size < room.calls && hasLiveJob(state)) {
    if (state.running.size > 0 && room.memory !== undefined) {
      askForRoom(served, room.memory);
      return;
    }
    const job = takeLiveJob(state);
    if (job !== undefined) {
      dispatch(served, job, { release: noRelease, megabytes: 0 });
    }
  }
  if (!hasLiveJob(state)) {
    withdrawAsking(state);
  }
}

function leave(served: Served, socket: Socket): void {
  const { running } = served.state;
  const alone =
    running.size === 1 && [...running.values()].some(({ job }) => job.socket === socket);
  if (alone) {
    stopEngine(served, undefined, undefined);
  } else if (!hasLiveJob(served.state)) {
    withdrawAsking(served.state);
  }
}

/** Queues the first line a caller sends and answers it once the shared engine has run it. */
export function accept(served: Served, socket: Socket): void {
  const received: string[] = [];
  socket.setEncoding('utf8');
  socket.on('error', () => undefined);
  socket.on('close', () => {
    leave(served, socket);
  });
  socket.on('data', (chunk: string) => {
    const end = chunk.indexOf('\n');
    if (end < 0) {
      received.push(chunk);
      return;
    }
    socket.removeAllListeners('data');
    enqueue(served.state, { socket, line: [...received, chunk.slice(0, end)].join('') });
    next(served);
  });
}
