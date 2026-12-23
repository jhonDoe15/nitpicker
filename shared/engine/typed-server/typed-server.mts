import { type Server, type Socket, createServer } from 'node:net';
import { availableParallelism } from 'node:os';
import { findEngine } from '../engine-binary.mts';
import { runMemoryMegabytes } from '../../processes/memory/available-memory.mts';
import { sharedCompilerLimitMegabytes } from '../../processes/memory/node-heap.mts';
import type { LastingLease, Semaphore } from '../../processes/memory/memory-lease.mts';
import {
  boundSocket,
  closeServer,
  removeSocketFolder,
} from '../../processes/sockets/local-socket.mts';
import type { Environment } from '../../processes/environment.mts';
import { sizedReservation } from './size/reservation.mts';
import type { Measure } from './size/size-watch.mts';
import { treeResidentMegabytes } from './size/tree-size.mts';
import { accept, withdrawAsking } from './typed-queue.mts';
import { type Engine, type Served, type State, emptyState } from './typed-state.mts';

export const TYPED_SERVER_VARIABLE = 'NITPICKER_TYPED_SERVER';
export const TYPED_CALL_LIMIT_MS = 20 * 60 * 1000;
const SWITCH_OFF = 'off';
const NO_ADDRESS = new Set(['', SWITCH_OFF]);
/** How long a call that waits for its turn on the shared server may take. */
export const QUEUED_CALL_LIMIT_MS = TYPED_CALL_LIMIT_MS * (availableParallelism() + 1);
const SERVE = 'typescript-typed-serve';
const STOP_GRACE_MS = 5000;
const GO_MEMORY_LIMIT = 'GOMEMLIMIT';
const SERVER_PROCESS_MEGABYTES = 512;
const CALL_SHARE = 2;
const SAMPLE_MS = 2000;
const MOST_OF_ADMISSION = 2;

export type TypedServer = {
  readonly environment: Readonly<Record<string, string>>;
  readonly close: () => Promise<void>;
  readonly failure?: string;
};

export type TypedServerOptions = {
  readonly binary?: string | undefined;
  readonly arguments?: readonly string[];
  readonly limitMs?: number;
  readonly memoryMegabytes?: number;
  readonly memory?: (Semaphore & Partial<LastingLease>) | undefined;
  readonly calls?: number;
  readonly measure?: Measure | undefined;
  readonly sampleMs?: number;
};

type Listening = {
  readonly server: Server;
  readonly sockets: ReadonlySet<Socket>;
  readonly folder: string | undefined;
};

const NO_SERVER: TypedServer = { environment: {}, close: () => Promise.resolve() };

function ended(engine: Engine | undefined): Promise<void> {
  if (engine === undefined || engine.child.exitCode !== null || engine.child.signalCode !== null) {
    return Promise.resolve();
  }
  const { child } = engine;
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => {
      child.kill('SIGKILL');
    }, STOP_GRACE_MS);
    child.once('error', reject);
    child.once('exit', () => {
      clearTimeout(timer);
      resolve();
    });
    child.stdin.end();
  });
}

async function closeAll(state: State, { server, sockets, folder }: Listening): Promise<void> {
  state.closed = true;
  withdrawAsking(state);
  const { engine, running } = state;
  state.engine = undefined;
  for (const { timer, release } of running.values()) {
    clearTimeout(timer);
    release();
  }
  if (running.size > 0) {
    engine?.child.kill();
  }
  running.clear();
  const results = await Promise.allSettled([
    ended(engine),
    closeServer(server, sockets),
    removeSocketFolder(folder),
  ]);
  const failed = results.find((result) => result.status === 'rejected');
  if (failed !== undefined) {
    throw new Error('The typed engine server did not close', { cause: failed.reason });
  }
}

function compilerEnvironment(environment: Environment, megabytes: number): Environment {
  return environment[GO_MEMORY_LIMIT] === undefined
    ? { ...environment, [GO_MEMORY_LIMIT]: `${String(megabytes)}MiB` }
    : environment;
}

function reservation(
  memory: TypedServerOptions['memory'],
  compilerMegabytes: number,
): Served['reserve'] {
  if (memory === undefined) {
    return undefined;
  }
  const lasting = { acquire: memory.acquireLasting ?? memory.acquire };
  return () =>
    sizedReservation(lasting, {
      floor: compilerMegabytes + SERVER_PROCESS_MEGABYTES,
      cap: Math.floor(runMemoryMegabytes() / MOST_OF_ADMISSION),
    });
}

function measuring(options: TypedServerOptions): Measure | undefined {
  return options.measure ?? (process.platform === 'linux' ? treeResidentMegabytes : undefined);
}

function servedBy(binary: string, environment: Environment, options: TypedServerOptions): Served {
  const compilerMegabytes = options.memoryMegabytes ?? sharedCompilerLimitMegabytes();
  return {
    state: emptyState(),
    room: {
      calls: options.calls ?? availableParallelism(),
      memory: options.memory,
      megabytes: Math.floor(compilerMegabytes / CALL_SHARE),
    },
    binary,
    arguments: options.arguments ?? [SERVE],
    environment: compilerEnvironment(environment, compilerMegabytes),
    limitMs: options.limitMs ?? TYPED_CALL_LIMIT_MS,
    reserve: reservation(options.memory, compilerMegabytes),
    measure: measuring(options),
    sampleMs: options.sampleMs ?? SAMPLE_MS,
  };
}

/**
 * Starts one engine server that runs the typed checks of every project in a run, several calls at once on one
 * compiler: one call whenever it is free, each further one once the run's ledger leases room for its program.
 */
export async function startTypedServer(
  environment: Environment,
  options: TypedServerOptions = {},
): Promise<TypedServer> {
  const binary = options.binary ?? findEngine(environment);
  if (binary === undefined || environment[TYPED_SERVER_VARIABLE] === SWITCH_OFF) {
    return NO_SERVER;
  }
  const served = servedBy(binary, environment, options);
  const sockets = new Set<Socket>();
  const server = createServer((socket) => {
    sockets.add(socket);
    socket.on('close', () => sockets.delete(socket));
    accept(served, socket);
  });
  const chosen = await boundSocket(server, { pipe: 'typed', folder: 'ts' });
  if ('failed' in chosen) {
    return { ...NO_SERVER, failure: chosen.failed };
  }
  server.unref();
  const listening = { server, sockets, folder: chosen.folder };
  return {
    environment: { [TYPED_SERVER_VARIABLE]: chosen.address },
    close: () => closeAll(served.state, listening),
  };
}

/** The address of the run's shared typed server, when the run started one. */
export function sharedTypedServer(environment: Environment): string | undefined {
  const address = environment[TYPED_SERVER_VARIABLE];
  return address === undefined || NO_ADDRESS.has(address) ? undefined : address;
}
