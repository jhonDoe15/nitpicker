import type { MessagePort, Worker } from 'node:worker_threads';
import { signalledWorker } from '../../../../../shared/processes/workers/signalled-worker.mts';
import { TOOL_RUN_CEILING_MS } from '../../../../../shared/processes/deadlines.mts';
import { checkoutModuleUrl } from '../../../../../shared/paths/checkout-module.mts';
import { fieldOf, listOf } from '../../../../../shared/values/readers.mts';
import { messagesOn, remainingMs } from './bridge-reads.mts';
import { runnerEnvironment } from './call-environment.config.mts';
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

function startBridge(): Bridge {
  const signal = new Int32Array(new SharedArrayBuffer(Int32Array.BYTES_PER_ELEMENT));
  const { worker, replies } = signalledWorker(WORKER, signal);
  const bridge: Bridge = { worker, signal, replies, next: 0, isDead: false };
  function stop(): void {
    bridge.isDead = true;
  }
  worker.on('error', stop);
  worker.on('exit', stop);
  return bridge;
}

function bridgeSlot(): { readonly live: () => Bridge; readonly forget: () => Bridge | undefined } {
  const held: Bridge[] = [];
  return {
    live() {
      const [existing] = held;
      if (existing !== undefined && !existing.isDead) {
        return existing;
      }
      const started = startBridge();
      held.splice(0, held.length, started);
      return started;
    },
    forget: () => held.splice(0)[0],
  };
}

const slot = bridgeSlot();

function received(bridge: Bridge, id: number): readonly unknown[] | undefined {
  for (const message of messagesOn(bridge.replies)) {
    if (fieldOf(message, 'id') === id) {
      return listOf(fieldOf(message, 'outcomes'));
    }
  }
  return undefined;
}

function answerOf(bridge: Bridge, id: number, rounds: number): readonly unknown[] | undefined {
  const giveUp = Date.now() + rounds * TOOL_RUN_CEILING_MS + ANSWER_GRACE_MS;
  for (const left of remainingMs(giveUp)) {
    const outcomes = received(bridge, id);
    if (outcomes !== undefined) {
      return outcomes;
    }
    const seen = Atomics.load(bridge.signal, 0);
    if (seen === WORKER_DIED) {
      return undefined;
    }
    Atomics.wait(bridge.signal, 0, seen, Math.min(WAIT_STEP_MS, left));
  }
  return undefined;
}

export function runToolCalls(tasks: readonly ToolCallTask[], limit: number): readonly unknown[] {
  const bridge = slot.live();
  bridge.next += 1;
  const id = bridge.next;
  bridge.worker.postMessage({
    id,
    tasks: JSON.stringify(tasks),
    limit,
    environment: runnerEnvironment(),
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
  slot.forget()?.worker.postMessage({ stop: true });
}
