import { EventEmitter } from 'node:events';
import { MessageChannel, receiveMessageOnPort } from 'node:worker_threads';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { WORKER_DIED } from './worker-bridge.mts';

const WORKER_THREADS = 'node:worker_threads';
const open: MessageChannel['port1'][] = [];

type Request = { readonly wait: Promise<void> };

async function served() {
  const { port1, port2 } = new MessageChannel();
  open.push(port1);
  const parent = new EventEmitter();
  const signal = new Int32Array(new SharedArrayBuffer(Int32Array.BYTES_PER_ELEMENT));
  const original = await vi.importActual<typeof import('node:worker_threads')>(WORKER_THREADS);
  vi.doMock(WORKER_THREADS, () => ({
    ...original,
    parentPort: parent,
    workerData: { signal, replies: port2 },
  }));
  vi.resetModules();
  const listeners = vi.spyOn(process, 'on').mockReturnValue(process);
  const { serveBridge } = await import('./worker-service.mts');
  const answered: number[] = [];
  serveBridge<Request & { readonly id: number }>({
    answer: async ({ id, wait }) => {
      answered.push(id);
      await wait;
      return { done: id };
    },
    errors: { write: () => undefined },
  });
  const died = listeners.mock.calls.find(([event]) => event === 'uncaughtException')?.[1];
  return { parent, signal, port: port1, answered, die: () => died?.() };
}

afterEach(() => {
  for (const port of open.splice(0)) port.close();
  vi.doUnmock(WORKER_THREADS);
  vi.restoreAllMocks();
  vi.resetModules();
});

describe('a worker that serves a bridge', () => {
  it('sends each answer with the number of its request', async () => {
    const { parent, port, signal } = await served();

    parent.emit('message', { id: 4, wait: Promise.resolve() });
    await vi.waitFor(() => {
      expect(Atomics.load(signal, 0)).toBe(4);
    });

    expect(receiveMessageOnPort(port)?.message).toEqual({ id: 4, reply: { done: 4 } });
  });

  it('answers nothing more once it died, neither an open request nor a new one', async () => {
    const { parent, port, signal, answered, die } = await served();
    const { promise, resolve } = Promise.withResolvers<undefined>();
    parent.emit('message', { id: 1, wait: promise });

    die();
    resolve(undefined);
    parent.emit('message', { id: 2, wait: Promise.resolve() });
    await promise;
    await Promise.resolve();

    expect(answered).toEqual([1]);
    expect(receiveMessageOnPort(port)).toBeUndefined();
    expect(Atomics.load(signal, 0)).toBe(WORKER_DIED);
  });
});
