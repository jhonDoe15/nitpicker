import {
  type MessagePort,
  receiveMessageOnPort,
  type Worker,
  type WorkerOptions,
} from 'node:worker_threads';
import { attempt } from '../../values/attempt/attempt.mts';
import { fieldOf } from '../../values/readers.mts';
import { signalledWorker } from './signalled-worker.mts';

type Bridge = {
  readonly worker: Worker;
  readonly signal: Int32Array;
  readonly replies: MessagePort;
  next: number;
  isDead: boolean;
};
type Wait = { readonly id: number; readonly timeoutMs: number; readonly startMs: number };
type BridgeOptions = Pick<WorkerOptions, 'env'> & { readonly startMs?: number };
type BridgeAnswer =
  { readonly kind: 'answer'; readonly reply: unknown } | { readonly kind: 'timeout' | 'died' };
export type WorkerBridge = {
  readonly ask: (request: object, timeoutMs: number) => BridgeAnswer;
  readonly stop: () => void;
};

export const WORKER_DIED = -1;
export const WORKER_READY = -2;
const NOT_STARTED = 0;
const START_MS = 30_000;
const WAIT_STEP_MS = 1000;

export function signalFrom(signal: Int32Array, value: number): void {
  Atomics.store(signal, 0, value);
  Atomics.notify(signal, 0);
}

function messagesOn(port: MessagePort): Iterable<unknown> {
  return {
    [Symbol.iterator]: () => ({
      next(): IteratorResult<unknown> {
        const received = receiveMessageOnPort(port);
        return received === undefined
          ? { done: true, value: undefined }
          : { done: false, value: received.message };
      },
    }),
  };
}

function remainingMs(giveUp: number): Iterable<number> {
  return {
    [Symbol.iterator]: () => ({
      next(): IteratorResult<number> {
        const left = giveUp - Date.now();
        return left > 0 ? { done: false, value: left } : { done: true, value: undefined };
      },
    }),
  };
}

function startBridge(script: URL, env: BridgeOptions['env']): Bridge {
  const signal = new Int32Array(new SharedArrayBuffer(Int32Array.BYTES_PER_ELEMENT));
  const { worker, replies } = signalledWorker(script, signal, env);
  const bridge: Bridge = { worker, signal, replies, next: 0, isDead: false };
  function stop(): void {
    bridge.isDead = true;
  }
  worker.on('error', stop);
  worker.on('exit', stop);
  return bridge;
}

function replyTo(bridge: Bridge, id: number): BridgeAnswer | undefined {
  for (const message of messagesOn(bridge.replies)) {
    if (fieldOf(message, 'id') === id) {
      return { kind: 'answer', reply: message };
    }
  }
  return undefined;
}

function awaitReply(bridge: Bridge, { id, timeoutMs, startMs }: Wait): BridgeAnswer {
  const startBy = Date.now() + startMs;
  for (const left of remainingMs(Date.now() + timeoutMs)) {
    const seen = Atomics.load(bridge.signal, 0);
    const answer = replyTo(bridge, id);
    if (answer !== undefined) {
      return answer;
    }
    if (seen === WORKER_DIED || (seen === NOT_STARTED && Date.now() >= startBy)) {
      return { kind: 'died' };
    }
    Atomics.wait(bridge.signal, 0, seen, Math.min(WAIT_STEP_MS, left));
  }
  return { kind: 'timeout' };
}

async function ended(worker: Worker): Promise<{ readonly kind: 'ended' | 'failed' }> {
  try {
    await worker.terminate();
    return { kind: 'ended' };
  } catch {
    return { kind: 'failed' };
  }
}

function isUsable(bridge: Bridge | undefined): bridge is Bridge {
  return bridge !== undefined && !bridge.isDead && Atomics.load(bridge.signal, 0) !== WORKER_DIED;
}

export function workerBridge(
  script: URL,
  { env, startMs = START_MS }: BridgeOptions = {},
): WorkerBridge {
  const held: { bridge: Bridge | undefined; cannotStart: boolean } = {
    bridge: undefined,
    cannotStart: false,
  };

  function drop(): void {
    if (held.bridge !== undefined) {
      void ended(held.bridge.worker);
    }
    held.bridge = undefined;
  }

  function live(): Bridge | undefined {
    if (held.cannotStart || isUsable(held.bridge)) {
      return held.bridge;
    }
    drop();
    const started = attempt(() => startBridge(script, env));
    held.bridge = started.ok ? started.value : undefined;
    held.cannotStart = !started.ok;
    return held.bridge;
  }

  return {
    ask(request, timeoutMs) {
      const bridge = live();
      if (bridge === undefined) {
        return { kind: 'died' };
      }
      bridge.next += 1;
      bridge.worker.postMessage({ ...request, id: bridge.next });
      const answer = awaitReply(bridge, { id: bridge.next, timeoutMs, startMs });
      if (answer.kind !== 'answer') {
        held.cannotStart = Atomics.load(bridge.signal, 0) === NOT_STARTED;
        drop();
      }
      return answer;
    },
    stop() {
      held.bridge?.worker.postMessage({ stop: true });
      held.bridge = undefined;
    },
  };
}
