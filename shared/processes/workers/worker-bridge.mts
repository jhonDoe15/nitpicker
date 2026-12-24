import {
  type MessagePort,
  receiveMessageOnPort,
  type Worker,
  type WorkerOptions,
} from 'node:worker_threads';
import { attempt } from '../../values/attempt/attempt.mts';
import { signalledWorker } from './signalled-worker.mts';

type Bridge = {
  readonly worker: Worker;
  readonly signal: Int32Array;
  readonly replies: MessagePort;
  next: number;
  isDead: boolean;
};
type Wait = { readonly timeoutMs: number; readonly startMs: number };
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

function awaitReply(bridge: Bridge, { timeoutMs, startMs }: Wait): BridgeAnswer {
  const startBy = Date.now() + startMs;
  for (const left of remainingMs(Date.now() + timeoutMs)) {
    const seen = Atomics.load(bridge.signal, 0);
    const received = receiveMessageOnPort(bridge.replies);
    if (received !== undefined) {
      return { kind: 'answer', reply: received.message };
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

type Held = { bridge: Bridge | undefined; cannotStart: boolean };
type Holder = {
  readonly script: URL;
  readonly env: BridgeOptions['env'];
  readonly startMs: number;
  readonly held: Held;
};

function drop({ held }: Holder): void {
  if (held.bridge !== undefined) {
    void ended(held.bridge.worker);
  }
  held.bridge = undefined;
}

function answerOf(holder: Holder, bridge: Bridge, timeoutMs: number): BridgeAnswer {
  try {
    return awaitReply(bridge, { timeoutMs, startMs: holder.startMs });
  } catch (error) {
    drop(holder);
    throw error;
  }
}

function live(holder: Holder): Bridge | undefined {
  const { script, env, held } = holder;
  if (held.cannotStart || isUsable(held.bridge)) {
    return held.bridge;
  }
  drop(holder);
  const started = attempt(() => startBridge(script, env));
  held.bridge = started.ok ? started.value : undefined;
  held.cannotStart = !started.ok;
  return held.bridge;
}

function ask(holder: Holder, request: object, timeoutMs: number): BridgeAnswer {
  const bridge = live(holder);
  if (bridge === undefined) {
    return { kind: 'died' };
  }
  bridge.next += 1;
  bridge.worker.postMessage({ ...request, id: bridge.next });
  const answer = answerOf(holder, bridge, timeoutMs);
  if (answer.kind !== 'answer') {
    holder.held.cannotStart = Atomics.load(bridge.signal, 0) === NOT_STARTED;
    drop(holder);
  }
  return answer;
}

function stopHeld({ held }: Holder): void {
  held.bridge?.worker.postMessage({ stop: true });
  held.bridge = undefined;
}

export function workerBridge(
  script: URL,
  { env, startMs = START_MS }: BridgeOptions = {},
): WorkerBridge {
  const held: Held = { bridge: undefined, cannotStart: false };
  const holder: Holder = { script, env, startMs, held };
  return {
    ask: (request, timeoutMs) => ask(holder, request, timeoutMs),
    stop: () => {
      stopHeld(holder);
    },
  };
}
