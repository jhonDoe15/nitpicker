import {
  MessageChannel,
  type MessagePort,
  Worker,
  receiveMessageOnPort,
} from 'node:worker_threads';
import { TOOL_RUN_CEILING_MS } from '../../../../../shared/processes/deadlines.mts';
import { checkoutModuleUrl } from '../../../../../shared/paths/checkout-module.mts';
import { fieldOf, listOf } from '../../../../../shared/values/readers.mts';
import { type ToolCallTask, WORKER_DIED } from './tool-call-types.mts';

type Bridge = {
  readonly worker: Worker;
  readonly signal: Int32Array;
  readonly replies: MessagePort;
  next: number;
  isDead: boolean;
};

const WORKER = checkoutModuleUrl(new URL('tool-calls-worker.mjs', import.meta.url));
const ANSWER_GRACE_MS = 60_000;
const WAIT_STEP_MS = 1000;
let current: Bridge | undefined;

function startBridge(): Bridge {
  const signal = new Int32Array(new SharedArrayBuffer(Int32Array.BYTES_PER_ELEMENT));
  const { port1, port2 } = new MessageChannel();
  const worker = new Worker(WORKER, {
    workerData: { signal, replies: port2 },
    transferList: [port2],
  });
  worker.unref();
  port1.unref();
  const bridge: Bridge = { worker, signal, replies: port1, next: 0, isDead: false };
  const stop = (): void => {
    bridge.isDead = true;
  };
  worker.on('error', stop);
  worker.on('exit', stop);
  return bridge;
}

function liveBridge(): Bridge {
  if (current === undefined || current.isDead) {
    current = startBridge();
  }
  return current;
}

function received(bridge: Bridge, id: number): readonly unknown[] | undefined {
  for (let message = receiveMessageOnPort(bridge.replies); message !== undefined;) {
    if (fieldOf(message.message, 'id') === id) {
      return listOf(fieldOf(message.message, 'outcomes'));
    }
    message = receiveMessageOnPort(bridge.replies);
  }
  return undefined;
}

function answerOf(bridge: Bridge, id: number, rounds: number): readonly unknown[] | undefined {
  const giveUp = Date.now() + rounds * TOOL_RUN_CEILING_MS + ANSWER_GRACE_MS;
  for (let now = Date.now(); now < giveUp; now = Date.now()) {
    const outcomes = received(bridge, id);
    if (outcomes !== undefined) {
      return outcomes;
    }
    const seen = Atomics.load(bridge.signal, 0);
    if (seen === WORKER_DIED) {
      return undefined;
    }
    Atomics.wait(bridge.signal, 0, seen, Math.min(WAIT_STEP_MS, giveUp - now));
  }
  return undefined;
}

export function runToolCalls(tasks: readonly ToolCallTask[], limit: number): readonly unknown[] {
  const bridge = liveBridge();
  bridge.next += 1;
  const id = bridge.next;
  bridge.worker.postMessage({
    id,
    tasks: JSON.stringify(tasks),
    limit,
    environment: { ...process.env },
  });
  const outcomes = answerOf(bridge, id, Math.ceil(tasks.length / Math.max(1, limit)));
  if (outcomes === undefined) {
    bridge.isDead = true;
    stopToolCalls();
    throw new Error('The Java tool calls did not finish');
  }
  return outcomes;
}

export function stopToolCalls(): void {
  const bridge = current;
  current = undefined;
  bridge?.worker.postMessage({ stop: true });
}
