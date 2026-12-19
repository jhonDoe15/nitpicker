import { MessageChannel } from 'node:worker_threads';
import { describe, expect, it } from 'vitest';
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
  it('yields the time left while the deadline is ahead', () => {
    const [first] = remainingMs(Date.now() + 60_000);

    expect(first).toBeGreaterThanOrEqual(59_000);
  });

  it('yields nothing once the deadline has passed', () => {
    expect(Array.from(remainingMs(Date.now() - 1))).toEqual([]);
  });
});
