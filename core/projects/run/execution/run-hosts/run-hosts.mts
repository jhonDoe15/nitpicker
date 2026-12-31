import type { PackageChecks } from '../capacity.mts';
import { createWeightedSemaphore, type Semaphore } from '../../../../diff/execution/capacity.mts';
import { SHARE_CHECKS } from '../../../../diff/execution/processes/packages/package-host.mts';
import type { Keeping } from '../../../../diff/execution/processes/idle-hosts.mts';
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
import { FORCE_KILL_DELAY_MS } from '../../../../diff/execution/processes/children.mts';
import {
  type RunningTask,
  endIdleHosts,
  startHostedTask,
} from '../../../../diff/execution/processes/host-pool.mts';

export type RunHosts = {
  readonly environment: Readonly<Record<string, string>>;
  readonly close: () => Promise<void>;
};

type HostOptions = {
  readonly memory?: Keeping['memory'];
  readonly workers?: number;
  readonly checks?: PackageChecks;
};

type Pools = {
  readonly checks: Keeping;
  readonly tools: Keeping;
  readonly slots: Semaphore;
};

type Request = {
  readonly packageCheck: boolean;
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
    packageCheck: fieldOf(value, 'packageCheck') === true,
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

function started(request: Request, pool: Keeping): RunningTask | { readonly failed: string } {
  try {
    return startHostedTask(
      {
        command: process.execPath,
        args: [request.script, ...request.args],
        cwd: request.cwd,
        env: request.env,
      },
      request.stdoutFile,
      { idleExitMs: IDLE_EXIT_MS, folders: 'any', pool },
    );
  } catch (error) {
    return { failed: String(error) };
  }
}

function serve(socket: Socket, line: string, pools: Pools): void {
  const request = requestOf(line);
  if (request === undefined) {
    answer(socket, { stderr: 'the request names no script or output file' });
    return;
  }
  if (!request.packageCheck) {
    launch(socket, request, pools.tools);
    return;
  }
  withPackageSlot(socket, pools.slots, () => {
    launch(socket, request, pools.checks);
  });
}

export function withPackageSlot(socket: Socket, slots: Semaphore, launchCheck: () => void): void {
  const stop = new AbortController();
  function cancel(): void {
    stop.abort();
    socket.end();
  }
  socket.once('end', cancel);
  socket.once('close', () => {
    stop.abort();
  });
  void launchInSlot({ socket, slots, signal: stop.signal }, () => {
    socket.off('end', cancel);
    launchCheck();
  });
}

async function launchInSlot(
  {
    socket,
    slots,
    signal,
  }: { readonly socket: Socket; readonly slots: Semaphore; readonly signal: AbortSignal },
  launchCheck: () => void,
): Promise<void> {
  try {
    const release = await slots.acquire(1, signal);
    if (socket.destroyed || socket.readableEnded) {
      release();
      socket.end();
      return;
    }
    socket.once('close', release);
    launchCheck();
  } catch (error) {
    if (!signal.aborted) {
      answer(socket, { stderr: String(error) });
    }
  }
}

function launch(socket: Socket, request: Request, pool: Keeping): void {
  const run = started(request, pool);
  if ('failed' in run) {
    answer(socket, { stderr: run.failed });
    return;
  }
  const stderr: string[] = [];
  let done = false;
  let forceKill: NodeJS.Timeout | undefined;
  function finish(reply: Answer): void {
    done = true;
    clearTimeout(forceKill);
    answer(socket, reply);
  }
  run.stderr?.on('data', (chunk: Buffer) => stderr.push(chunk.toString('utf8')));
  run.events.once('close', (status: number | undefined, signal: NodeJS.Signals | undefined) => {
    finish({ status, stderr: stderr.join(''), signal });
  });
  run.events.once('error', (error: Error) => {
    finish({ stderr: error.message });
  });
  socket.once('end', () => {
    if (!done) {
      run.signal('SIGTERM');
      forceKill = setTimeout(() => {
        run.signal('SIGKILL');
      }, FORCE_KILL_DELAY_MS);
      forceKill.unref();
    }
  });
  socket.once('close', () => {
    if (!done) {
      clearTimeout(forceKill);
      run.signal('SIGKILL');
    }
  });
}

function accept(socket: Socket, pools: Pools): void {
  const received: string[] = [];
  function endEarly(): void {
    socket.end();
  }
  socket.setEncoding('utf8');
  socket.on('error', () => undefined);
  socket.once('end', endEarly);
  socket.on('data', (chunk: string) => {
    const end = chunk.indexOf('\n');
    if (end < 0) {
      received.push(chunk);
      return;
    }
    socket.off('end', endEarly);
    socket.removeAllListeners('data');
    serve(socket, [...received, chunk.slice(0, end)].join(''), pools);
  });
}

async function closeAll(
  {
    server,
    sockets,
    folder,
  }: {
    readonly server: Server;
    readonly sockets: ReadonlySet<Socket>;
    readonly folder: string | undefined;
  },
  pools: Pools,
) {
  await closeServer(server, sockets);
  endIdleHosts(pools.checks);
  endIdleHosts(pools.tools);
  await removeSocketFolder(folder);
}

/**
 * Starts the run's shared hosts: long-lived Node processes that run hostable scripts (`hostedRun`) for every
 * package in turn, so a script's module graph loads once per host instead of once per package.
 */
export async function startRunHosts(
  environment: Environment,
  { memory, workers = 1, checks = 'local' }: HostOptions = {},
): Promise<RunHosts> {
  if (environment[RUN_HOSTS_VARIABLE] === SWITCH_OFF) {
    return NO_HOSTS;
  }
  const parallel = resolveMaxParallel(environment);
  const slots = checks === 'single' ? 1 : parallel;
  const pools: Pools = {
    checks: { maxIdle: slots, lingerMs: IDLE_EXIT_MS, memory },
    tools: { maxIdle: parallel * Math.max(1, workers), lingerMs: IDLE_EXIT_MS, memory },
    slots: createWeightedSemaphore(slots),
  };
  const sockets = new Set<Socket>();
  const server = createServer({ allowHalfOpen: true }, (socket) => {
    sockets.add(socket);
    socket.on('close', () => sockets.delete(socket));
    accept(socket, pools);
  });
  const chosen = await boundSocket(server, { pipe: 'hosts', folder: 'hosts' });
  if ('failed' in chosen) {
    return NO_HOSTS;
  }
  server.unref();
  return {
    environment: {
      [RUN_HOSTS_VARIABLE]: chosen.address,
      [SHARE_CHECKS]: checks === 'local' ? '0' : '1',
    },
    close: () => closeAll({ server, sockets, folder: chosen.folder }, pools),
  };
}
