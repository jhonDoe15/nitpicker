import { type ChildProcessWithoutNullStreams, spawn } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { createInterface } from 'node:readline';
import { checkoutModuleUrl } from '../../../../../shared/paths/checkout-module.mts';
import {
  fieldOf,
  numberOr,
  optionalText,
  parseJson,
} from '../../../../../shared/values/readers.mts';
import { randomUUID } from 'node:crypto';
import type { CallReply, CallRequest } from './node-calls.mts';
import { doneMarker } from './call-protocol.mts';

export type PooledReply = CallReply & { readonly stdout: string; readonly unserved?: true };
export type PoolRequest = Omit<CallRequest, 'id'>;
export type CallPool = {
  readonly run: (request: PoolRequest, timeoutMs: number) => Promise<PooledReply>;
  readonly stop: () => void;
};
type Waiting = {
  readonly done: (reply: PooledReply) => void;
  readonly stdout: string[];
  readonly marker: string;
};
type Server = {
  readonly child: ChildProcessWithoutNullStreams;
  readonly errors: string[];
  waiting: Waiting | undefined;
  isGone: boolean;
  hasStarted: boolean;
};

const CALL_SERVER = fileURLToPath(checkoutModuleUrl(new URL('node-calls.mjs', import.meta.url)));
const KEPT_ERROR_CHARACTERS = 4000;

function replyOf(text: string, stdout: readonly string[]): PooledReply {
  const value = parseJson(text);
  const message = optionalText(fieldOf(value, 'message'));
  return {
    status: numberOr(fieldOf(value, 'status'), 1),
    value: fieldOf(value, 'value'),
    stderr: optionalText(fieldOf(value, 'stderr')) ?? '',
    stdout: stdout.join(''),
    ...(message === undefined ? {} : { message }),
  };
}

function gone(server: Server, message: string, unserved = false): void {
  server.isGone = true;
  const waiting = server.waiting;
  server.waiting = undefined;
  const errors = server.errors.join('').slice(-KEPT_ERROR_CHARACTERS).trim();
  waiting?.done({
    status: 1,
    message: errors === '' ? message : `${message}: ${errors}`,
    stderr: errors,
    stdout: waiting.stdout.join(''),
    ...(unserved ? { unserved } : {}),
  });
}

function onLine(server: Server, line: string): void {
  const waiting = server.waiting;
  if (waiting === undefined) {
    return;
  }
  const at = line.indexOf(waiting.marker);
  if (at === -1) {
    waiting.stdout.push(`${line}\n`);
    return;
  }
  if (at > 0) {
    waiting.stdout.push(line.slice(0, at));
  }
  server.waiting = undefined;
  waiting.done(replyOf(line.slice(at + waiting.marker.length), waiting.stdout));
}

type PoolOptions = { readonly environment?: NodeJS.ProcessEnv; readonly node?: string };

function startServer({ environment, node = process.execPath }: PoolOptions): Server {
  const child = spawn(node, [CALL_SERVER], {
    stdio: ['pipe', 'pipe', 'pipe'],
    env: environment,
    windowsHide: true,
  });
  const server: Server = {
    child,
    errors: [],
    waiting: undefined,
    isGone: false,
    hasStarted: false,
  };
  child.on('spawn', () => {
    server.hasStarted = true;
  });
  child.stderr.setEncoding('utf8');
  child.stderr.on('data', (chunk: string) => server.errors.push(chunk));
  child.stdin.on('error', () => undefined);
  createInterface({ input: child.stdout, crlfDelay: Infinity }).on('line', (line) => {
    onLine(server, line);
  });
  child.on('error', (error) => {
    gone(server, `the Node call host could not run: ${error.message}`, !server.hasStarted);
  });
  child.on('close', (code, signal) => {
    gone(server, `the Node call host ended (${signal ?? `exit code ${String(code)}`})`);
  });
  return server;
}

function callOn(server: Server, call: PoolRequest, timeoutMs: number): Promise<PooledReply> {
  const request: CallRequest = { ...call, id: randomUUID() };
  return new Promise((resolve) => {
    const timer = setTimeout(() => {
      server.child.kill('SIGKILL');
      gone(server, `the call ${request.name} of ${request.url} ran past ${String(timeoutMs)} ms`);
    }, timeoutMs);
    server.waiting = {
      stdout: [],
      marker: doneMarker(request.id),
      done(reply) {
        clearTimeout(timer);
        resolve(reply);
      },
    };
    server.child.stdin.write(`${JSON.stringify(request)}\n`);
  });
}

function borrowed(idle: Server[], all: Set<Server>): Server | undefined {
  const live = idle.splice(0).filter((server) => !server.isGone);
  for (const server of all) {
    if (server.isGone) {
      all.delete(server);
    }
  }
  const server = live.pop();
  for (const kept of live) {
    idle.push(kept);
  }
  return server;
}

export function callPool(options: PoolOptions = {}): CallPool {
  const idle: Server[] = [];
  const all = new Set<Server>();
  return {
    async run(request, timeoutMs) {
      const server = borrowed(idle, all) ?? startServer(options);
      all.add(server);
      const reply = await callOn(server, request, timeoutMs);
      if (server.isGone) {
        all.delete(server);
      } else {
        idle.push(server);
      }
      return reply;
    },
    stop() {
      try {
        for (const server of all) {
          server.child.stdin.end();
        }
      } finally {
        all.clear();
        idle.length = 0;
      }
    },
  };
}
