import { keepIdleHosts } from '../../../../diff/execution/processes/idle-hosts.mts';
import { sharedMemoryOf } from '../../../../../shared/processes/memory/memory-lease.mts';
import { resolveMaxParallel } from '../../../../../shared/processes/machine-capacity.mts';
import { type Server, type Socket, createServer } from 'node:net';
import {
  boundSocket,
  closeServer,
  removeSocketFolder,
} from '../../../../../shared/processes/sockets/local-socket.mts';
import { RUN_HOSTS_VARIABLE } from '../../../../../shared/processes/run-hosts/run-host-client.mts';
import type { Environment } from '../../../../../shared/processes/environment.mts';
import { valueOr } from '../../../../../shared/values/attempt/attempt.mts';
import {
  fieldOf,
  fieldsOf,
  parseJson,
  textOf,
  textsOf,
} from '../../../../../shared/values/readers.mts';
import {
  type RunningTask,
  endIdleHosts,
  startHostedTask,
} from '../../../../diff/execution/processes/host-pool.mts';

export type RunHosts = {
  readonly environment: Readonly<Record<string, string>>;
  readonly close: () => Promise<void>;
};

type Request = {
  readonly script: string;
  readonly args: readonly string[];
  readonly cwd: string;
  readonly env: Readonly<Record<string, string>>;
  readonly stdoutFile: string;
};

const SWITCH_OFF = 'off';
const IDLE_EXIT_MS = 30_000;
const NO_HOSTS: RunHosts = { environment: {}, close: () => Promise.resolve() };

function stringsOf(value: unknown): Record<string, string> {
  return Object.fromEntries(
    Object.entries(fieldsOf(value)).filter(
      (entry): entry is [string, string] => typeof entry[1] === 'string',
    ),
  );
}

function requestOf(line: string): Request | undefined {
  const value: unknown = valueOr(() => parseJson(line), undefined);
  const script = textOf(fieldOf(value, 'script'));
  const stdoutFile = textOf(fieldOf(value, 'stdoutFile'));
  if (script === '' || stdoutFile === '') {
    return undefined;
  }
  return {
    script,
    args: textsOf(fieldOf(value, 'args')),
    cwd: textOf(fieldOf(value, 'cwd')),
    env: stringsOf(fieldOf(value, 'env')),
    stdoutFile,
  };
}

type Answer = {
  readonly status?: number | undefined;
  readonly stderr: string;
  readonly signal?: NodeJS.Signals | undefined;
};

function answer(socket: Socket, reply: Answer): void {
  socket.end(`${JSON.stringify(reply)}\n`);
}

function started(request: Request): RunningTask | { readonly failed: string } {
  try {
    return startHostedTask(
      {
        command: process.execPath,
        args: [request.script, ...request.args],
        cwd: request.cwd,
        env: request.env,
      },
      request.stdoutFile,
      { idleExitMs: IDLE_EXIT_MS, folders: 'any' },
    );
  } catch (error) {
    return { failed: String(error) };
  }
}

function serve(socket: Socket, line: string): void {
  const request = requestOf(line);
  if (request === undefined) {
    answer(socket, { stderr: 'the request names no script or output file' });
    return;
  }
  const run = started(request);
  if ('failed' in run) {
    answer(socket, { stderr: run.failed });
    return;
  }
  const stderr: string[] = [];
  let done = false;
  run.stderr?.on('data', (chunk: Buffer) => stderr.push(chunk.toString('utf8')));
  run.events.once('close', (status: number | undefined, signal: NodeJS.Signals | undefined) => {
    done = true;
    answer(socket, { status, stderr: stderr.join(''), signal });
  });
  run.events.once('error', (error: Error) => {
    done = true;
    answer(socket, { stderr: error.message });
  });
  socket.once('close', () => {
    if (!done) {
      run.signal('SIGKILL');
    }
  });
}

function accept(socket: Socket): void {
  const received: string[] = [];
  socket.setEncoding('utf8');
  socket.on('error', () => undefined);
  socket.on('data', (chunk: string) => {
    const end = chunk.indexOf('\n');
    if (end < 0) {
      received.push(chunk);
      return;
    }
    socket.removeAllListeners('data');
    serve(socket, [...received, chunk.slice(0, end)].join(''));
  });
}

async function closeAll(server: Server, sockets: ReadonlySet<Socket>, folder: string | undefined) {
  await closeServer(server, sockets);
  endIdleHosts();
  keepIdleHosts(undefined);
  await removeSocketFolder(folder);
}

/**
 * Starts the run's shared hosts: long-lived Node processes that run hostable scripts (`hostedRun`) for every
 * package in turn, so a script's module graph loads once per host instead of once per package.
 */
export async function startRunHosts(environment: Environment): Promise<RunHosts> {
  if (environment[RUN_HOSTS_VARIABLE] === SWITCH_OFF) {
    return NO_HOSTS;
  }
  const sockets = new Set<Socket>();
  const server = createServer((socket) => {
    sockets.add(socket);
    socket.on('close', () => sockets.delete(socket));
    accept(socket);
  });
  const chosen = await boundSocket(server, { pipe: 'hosts', folder: 'hosts' });
  if ('failed' in chosen) {
    return NO_HOSTS;
  }
  server.unref();
  keepIdleHosts({
    maxIdle: resolveMaxParallel(environment),
    lingerMs: IDLE_EXIT_MS,
    memory: sharedMemoryOf(environment),
  });
  return {
    environment: { [RUN_HOSTS_VARIABLE]: chosen.address },
    close: () => closeAll(server, sockets, chosen.folder),
  };
}
