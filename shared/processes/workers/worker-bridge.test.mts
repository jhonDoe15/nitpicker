import { SHARE_ENV } from 'node:worker_threads';
import { afterEach, describe, expect, it } from 'vitest';
import { checkoutModuleUrl } from '../../paths/checkout-module.mts';
import { workerBridge, type WorkerBridge } from './worker-bridge.mts';

const PROBE = checkoutModuleUrl(new URL('test-support/probe-worker.mjs', import.meta.url));
const MISSING = new URL('test-support/no-such-worker.mjs', import.meta.url);
const VARIABLE = 'NITPICKER_BRIDGE_PROBE';
const LONG_MS = 60_000;
const SHORT_MS = 50;
const open: WorkerBridge[] = [];

function bridged(...options: Parameters<typeof workerBridge>): WorkerBridge {
  const bridge = workerBridge(...options);
  open.push(bridge);
  return bridge;
}

afterEach(() => {
  for (const bridge of open.splice(0)) bridge.stop();
  Reflect.deleteProperty(process.env, VARIABLE);
});

describe('workerBridge', () => {
  it('answers every request from one worker and skips replies to other requests', () => {
    const bridge = bridged(PROBE);

    expect(bridge.ask({ mode: 'echo' }, LONG_MS)).toMatchObject({ reply: { id: 1, count: 1 } });
    expect(bridge.ask({ mode: 'other-id-first' }, LONG_MS)).toMatchObject({
      kind: 'answer',
      reply: { id: 2, count: 2 },
    });
  });

  it('shows a worker with a shared environment the variables set after it started', () => {
    const bridge = bridged(PROBE, { env: SHARE_ENV });
    bridge.ask({ mode: 'echo' }, LONG_MS);
    process.env[VARIABLE] = 'later';

    expect(bridge.ask({ mode: 'echo', variable: VARIABLE }, LONG_MS)).toMatchObject({
      reply: { variable: 'later' },
    });
  });

  it.each([
    ['timeout', 'silent', SHORT_MS],
    ['died', 'die', LONG_MS],
    ['died', 'exit', LONG_MS],
  ] as const)(
    'reports %s and starts a new worker for the next request',
    (kind, mode, timeoutMs) => {
      const bridge = bridged(PROBE);
      bridge.ask({ mode: 'echo' }, LONG_MS);

      expect(bridge.ask({ mode }, timeoutMs)).toEqual({ kind });
      expect(bridge.ask({ mode: 'echo' }, LONG_MS)).toMatchObject({ reply: { count: 1 } });
    },
  );

  it('gives up on a worker that never starts and does not try it again', () => {
    const bridge = bridged(MISSING, { startMs: SHORT_MS });
    bridge.ask({}, LONG_MS);
    const started = performance.now();

    expect(bridge.ask({}, LONG_MS)).toEqual({ kind: 'died' });
    expect(performance.now() - started).toBeLessThan(SHORT_MS);
  });
});
