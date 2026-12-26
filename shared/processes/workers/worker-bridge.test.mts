import { SHARE_ENV } from 'node:worker_threads';
import { afterEach, describe, expect, it, vi } from 'vitest';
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

function sleepUntilAnswered(): void {
  bridged(PROBE).ask({ mode: 'count' }, LONG_MS);
  Atomics.wait(new Int32Array(new SharedArrayBuffer(Int32Array.BYTES_PER_ELEMENT)), 0, 0, SHORT_MS);
}

function answered(count: number, value = 'unset') {
  return { kind: 'answer', reply: { count, value } };
}

afterEach(() => {
  for (const bridge of open.splice(0)) bridge.stop();
  vi.restoreAllMocks();
  vi.unstubAllEnvs();
});

describe('workerBridge', () => {
  it('answers every request from one worker', () => {
    const bridge = bridged(PROBE);

    expect(bridge.ask({ mode: 'count' }, LONG_MS)).toEqual(answered(1));
    expect(bridge.ask({ mode: 'count' }, LONG_MS)).toEqual(answered(2));
  });

  it('shows a worker with a shared environment the variables set after it started', () => {
    const bridge = bridged(PROBE, { env: SHARE_ENV });
    bridge.ask({ mode: 'count' }, LONG_MS);
    vi.stubEnv(VARIABLE, 'later');

    expect(bridge.ask({ mode: 'count', variable: VARIABLE }, LONG_MS)).toEqual(
      answered(2, 'later'),
    );
  });

  it.each([
    ['timeout', 'silent', SHORT_MS],
    ['died', 'fail', LONG_MS],
    ['died', 'exit', LONG_MS],
  ] as const)(
    'reports %s for a worker told to %s and starts a new one for the next request',
    (kind, mode, timeoutMs) => {
      const bridge = bridged(PROBE);
      bridge.ask({ mode: 'count' }, LONG_MS);

      expect(bridge.ask({ mode }, timeoutMs)).toEqual({ kind });
      expect(bridge.ask({ mode: 'count' }, LONG_MS)).toEqual(answered(1));
    },
  );

  it('answers each of two requests that were begun together, in any order', () => {
    const bridge = bridged(PROBE);
    const first = bridge.begin({ mode: 'count' }, LONG_MS);
    const second = bridge.begin({ mode: 'count' }, LONG_MS);

    expect([second(), first()]).toEqual([answered(2), answered(1)]);
  });

  it('never takes the answer to one request for the answer to another that failed', () => {
    const bridge = bridged(PROBE);
    const failed = bridge.begin({ mode: 'fail' }, LONG_MS);
    const later = bridge.begin({ mode: 'count' }, LONG_MS);
    sleepUntilAnswered();

    expect([failed(), later()]).toEqual([{ kind: 'died' }, { kind: 'died' }]);
  });

  it('gives up on every begun request once the worker is gone', () => {
    const bridge = bridged(PROBE);
    const first = bridge.begin({ mode: 'silent' }, SHORT_MS);
    const second = bridge.begin({ mode: 'silent' }, LONG_MS);

    expect([first(), second()]).toEqual([{ kind: 'timeout' }, { kind: 'died' }]);
  });

  it('starts a new worker after a wait that failed, so no late reply answers the next request', () => {
    const bridge = bridged(PROBE);
    bridge.ask({ mode: 'count' }, LONG_MS);
    vi.spyOn(Atomics, 'wait').mockImplementationOnce(() => {
      throw new Error('the wait failed');
    });

    expect(() => bridge.ask({ mode: 'silent' }, LONG_MS)).toThrow('the wait failed');
    expect(bridge.ask({ mode: 'count' }, LONG_MS)).toEqual(answered(1));
  });

  it('reports a script that no worker can run as a worker that died', () => {
    const bridge = bridged(new URL('https://localhost/worker.mjs'));

    expect(bridge.ask({}, LONG_MS)).toEqual({ kind: 'died' });
  });

  it('gives up on a worker that never starts and does not wait for it again', () => {
    const bridge = bridged(MISSING, { startMs: SHORT_MS });

    expect(bridge.ask({}, LONG_MS)).toEqual({ kind: 'died' });

    const wait = vi.spyOn(Atomics, 'wait');

    expect(bridge.ask({}, LONG_MS)).toEqual({ kind: 'died' });
    expect(wait).not.toHaveBeenCalled();
  });
});
