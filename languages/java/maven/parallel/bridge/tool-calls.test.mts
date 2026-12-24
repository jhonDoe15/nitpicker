import path from 'node:path';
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

  it('gives up with an error when the worker is reported dead before it answers', () => {
    const file = path.join(trees.tree(), 'marker');
    vi.spyOn(Atomics, 'wait').mockImplementation((signal, index) => {
      if (signal instanceof Int32Array) {
        Atomics.store(signal, index, WORKER_DIED);
      }
      return 'ok';
    });

    expect(() =>
      runToolCalls([{ url: TOOLS_URL, name: 'writeMarker', options: { file, text: 'x' } }], 1),
    ).toThrow(new Error('The Java tool calls did not finish'));
  });
});
