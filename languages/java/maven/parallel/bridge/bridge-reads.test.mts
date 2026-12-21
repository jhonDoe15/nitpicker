import { MessageChannel } from 'node:worker_threads';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { messagesOn, remainingMs } from '../calls/bridge-reads.mts';

describe('messagesOn', () => {
  it('reads the messages waiting on a port and then stops', () => {
    const { port1, port2 } = new MessageChannel();
    port1.postMessage('first');
    port1.postMessage('second');

    const received = Array.from(messagesOn(port2));
    port1.close();
    port2.close();

    expect(received).toEqual(['first', 'second']);
  });
});

describe('remainingMs', () => {
  const NOW = new Date('2030-01-01T00:00:00Z');

  beforeEach(() => {
    vi.useFakeTimers();
    vi.setSystemTime(NOW);
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it('yields the time left while the deadline is ahead', () => {
    const [first] = remainingMs(NOW.getTime() + 60_000);

    expect(first).toBe(60_000);
  });

  it('yields nothing once the deadline has passed', () => {
    expect(Array.from(remainingMs(NOW.getTime() - 1))).toEqual([]);
  });
});
