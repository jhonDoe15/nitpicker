import { EventEmitter } from 'node:events';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { MessageChannel, receiveMessageOnPort } from 'node:worker_threads';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { temporaryTrees } from '../../../test-support/temporary-trees.mts';
import { checkoutModuleUrl } from '../../../../../shared/paths/checkout-module.mts';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import type { PooledReply } from '../../../builds/host/calls/call-pool.mts';
import { type ToolCallBatch, WORKER_DIED } from './tool-call-types.mts';

const TOOLS_URL = checkoutModuleUrl(
  new URL('../test-support/marker-tools.mjs', import.meta.url),
).href;
const WORKER_THREADS = 'node:worker_threads';
const trees = temporaryTrees('nitpicker-tool-calls-worker-');

afterEach(() => {
  trees.cleanup();
  vi.doUnmock(WORKER_THREADS);
  vi.resetModules();
});

function reply(fields: Partial<PooledReply>): PooledReply {
  return { status: 1, value: undefined, stderr: '', stdout: '', ...fields };
}

function toolTask(name: string, options: Readonly<Record<string, string>>) {
  return { url: TOOLS_URL, name, options };
}

function batchOf(id: number, tasks: unknown, limit = 2): ToolCallBatch {
  return { id, tasks: JSON.stringify(tasks), limit, environment: process.env };
}

async function served(fake: EventEmitter & { close: () => void }, signal: Int32Array | string) {
  const { port1, port2 } = new MessageChannel();
  const original = await vi.importActual<typeof import('node:worker_threads')>(WORKER_THREADS);
  vi.doMock(WORKER_THREADS, () => ({
    ...original,
    parentPort: fake,
    workerData: { signal, replies: port2 },
  }));
  vi.resetModules();
  const before = {
    exceptions: process.listeners('uncaughtException'),
    rejections: process.listeners('unhandledRejection'),
  };
  await import('./tool-calls-worker.mts');
  const added = [
    ...process.listeners('uncaughtException').filter((entry) => !before.exceptions.includes(entry)),
    ...process
      .listeners('unhandledRejection')
      .filter((entry) => !before.rejections.includes(entry)),
  ];
  return { port1, added };
}

function parentOf(): EventEmitter & { close: () => void } {
  return Object.assign(new EventEmitter(), { close: vi.fn() });
}

async function waitForReply(port: MessageChannel['port1']): Promise<unknown> {
  return vi.waitFor(() => {
    const received: unknown = receiveMessageOnPort(port);
    if (received === undefined) {
      throw new Error('no reply yet');
    }
    return fieldOf(received, 'message');
  });
}

describe('outcomeOf', () => {
  it('reports a reply nobody served as unserved', async () => {
    const { outcomeOf } = await import('./tool-calls-worker.mts');

    expect(outcomeOf(reply({ unserved: true }))).toEqual({ unserved: true });
  });

  it('reports a successful reply as no error', async () => {
    const { outcomeOf } = await import('./tool-calls-worker.mts');

    expect(outcomeOf(reply({ status: 0 }))).toEqual({});
  });

  it('reports the message of a failed reply', async () => {
    const { outcomeOf } = await import('./tool-calls-worker.mts');

    expect(outcomeOf(reply({ message: 'boom', stderr: 'noise' }))).toEqual({
      error: { message: 'boom' },
    });
  });

  it('falls back to the trimmed standard error and then to the exit code', async () => {
    const { outcomeOf } = await import('./tool-calls-worker.mts');

    expect(outcomeOf(reply({ stderr: ' bad input \n' }))).toEqual({
      error: { message: 'bad input' },
    });
    expect(outcomeOf(reply({ status: 3 }))).toEqual({ error: { message: 'exit code 3' } });
  });
});

describe('the tool call worker', () => {
  it('answers a batch of tool calls and signals its id', async () => {
    const root = trees.tree();
    const file = path.join(root, 'marker');
    const signal = new Int32Array(new SharedArrayBuffer(Int32Array.BYTES_PER_ELEMENT));
    const fake = parentOf();
    const { port1, added } = await served(fake, signal);
    const failing = toolTask('failWith', { message: 'tool failed' });

    fake.emit('message', batchOf(7, [toolTask('writeMarker', { file, text: 'done' }), failing]));
    const message = await waitForReply(port1);

    expect(fieldOf(message, 'id')).toBe(7);
    expect(fieldOf(message, 'outcomes')).toEqual([{}, { error: { message: 'tool failed' } }]);
    expect(readFileSync(file, 'utf8')).toBe('done');
    expect(Atomics.load(signal, 0)).toBe(7);
    fake.emit('message', { stop: true });
    for (const entry of added) {
      process.off('uncaughtException', entry);
      process.off('unhandledRejection', entry);
    }
    port1.close();
  });

  it('answers a batch it cannot read with an error outcome', async () => {
    const signal = new Int32Array(new SharedArrayBuffer(Int32Array.BYTES_PER_ELEMENT));
    const fake = parentOf();
    const { port1, added } = await served(fake, signal);

    fake.emit('message', { id: 2, tasks: 'not json', limit: 1, environment: {} });
    const message = await waitForReply(port1);

    expect(fieldOf(fieldOf(fieldOf(message, 'outcomes'), '0'), 'error')).toEqual({
      message: 'Unexpected token \'o\', "not json" is not valid JSON',
    });
    fake.emit('message', { stop: true });
    for (const entry of added) {
      process.off('uncaughtException', entry);
      process.off('unhandledRejection', entry);
    }
    port1.close();
  });

  it('marks itself dead when an error escapes', async () => {
    const signal = new Int32Array(new SharedArrayBuffer(Int32Array.BYTES_PER_ELEMENT));
    const fake = parentOf();
    const { port1, added } = await served(fake, signal);

    for (const entry of added) {
      Reflect.apply(entry, undefined, [new Error('escaped'), 'uncaughtException']);
    }

    expect(Atomics.load(signal, 0)).toBe(WORKER_DIED);
    for (const entry of added) {
      process.off('uncaughtException', entry);
      process.off('unhandledRejection', entry);
    }
    port1.close();
  });

  it('stops its pool and closes its ports when told to stop', async () => {
    const signal = new Int32Array(new SharedArrayBuffer(Int32Array.BYTES_PER_ELEMENT));
    const fake = parentOf();
    const { port1, added } = await served(fake, signal);

    fake.emit('message', { stop: true });

    expect(fake.close).toHaveBeenCalledTimes(1);
    for (const entry of added) {
      process.off('uncaughtException', entry);
      process.off('unhandledRejection', entry);
    }
    port1.close();
  });

  it('does nothing when it is not started as a worker with its channels', async () => {
    const fake = parentOf();

    const { added } = await served(fake, 'no signal');

    expect(added).toEqual([]);
    expect(fake.listenerCount('message')).toBe(0);
  });
});
