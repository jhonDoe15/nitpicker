import path from 'node:path';
import { Worker } from 'node:worker_threads';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { temporaryTrees } from '../../../test-support/temporary-trees.mts';
import { checkoutModuleUrl } from '../../../../../shared/paths/checkout-module.mts';
import { runToolCalls, stopToolCalls } from '../calls/tool-calls.mts';
import { WORKER_DIED } from '../../../../../shared/processes/workers/worker-bridge.mts';

const TOOLS_URL = checkoutModuleUrl(
  new URL('../test-support/marker-tools.mjs', import.meta.url),
).href;
const trees = temporaryTrees('nitpicker-tool-calls-');

afterEach(() => {
  vi.restoreAllMocks();
  stopToolCalls();
  trees.cleanup();
});

describe('runToolCalls', () => {
  it('returns the outcome of every call the worker answered', () => {
    const file = path.join(trees.tree(), 'marker');
    const calls = [
      { url: TOOLS_URL, name: 'writeMarker', options: { file, text: 'x' } },
      { url: TOOLS_URL, name: 'failWith', options: { message: 'no' } },
    ];

    expect(runToolCalls(calls, 2)).toEqual([{}, { error: { message: 'no' } }]);
  });

  it('gives up with an error when the worker does not answer the call it was sent', () => {
    const file = path.join(trees.tree(), 'marker');
    const prototype: { readonly postMessage: (this: Worker, value: unknown) => void } =
      Worker.prototype;
    const post = prototype.postMessage;
    vi.spyOn(Worker.prototype, 'postMessage').mockImplementation(function (
      this: Worker,
      value: unknown,
    ) {
      post.call(
        this,
        typeof value === 'object' && value !== null && 'id' in value
          ? { ...value, id: 101 }
          : value,
      );
    });
    const wait = Atomics.wait.bind(Atomics);
    const waits = vi.spyOn(Atomics, 'wait').mockImplementation((signal, index, value, timeout) => {
      if (waits.mock.calls.length > 1 && signal instanceof Int32Array) {
        Atomics.store(signal, index, WORKER_DIED);
        return 'ok';
      }
      return wait(signal, index, value, timeout);
    });

    expect(() =>
      runToolCalls([{ url: TOOLS_URL, name: 'writeMarker', options: { file, text: 'x' } }], 1),
    ).toThrow(new Error('The Java tool calls did not finish'));
  });
});
