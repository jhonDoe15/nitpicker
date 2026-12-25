import { describe, expect, it } from 'vitest';
import { PAUSE_MS, WRITES_PER_RUN, pacedWrites } from './writes.mts';

function recorded() {
  const events: string[] = [];
  const writes = pacedWrites((milliseconds) => events.push(`pause ${String(milliseconds)}`));
  const send = (write: () => void = () => events.push('write')) => writes.send(write);
  return { events, writes, send };
}

describe('paced writes', () => {
  it('waits between writes, not before the first', () => {
    const { events, send } = recorded();
    expect([send(), send()]).toEqual([true, true]);
    expect(events).toEqual(['write', `pause ${String(PAUSE_MS)}`, 'write']);
  });

  it('stops at the number of writes one run may make', () => {
    const { events, writes, send } = recorded();
    const sent = Array.from({ length: WRITES_PER_RUN + 1 }, () => send());
    expect(sent.filter(Boolean)).toHaveLength(WRITES_PER_RUN);
    expect(events.filter((event) => event === 'write')).toHaveLength(WRITES_PER_RUN);
    expect(writes.stopReason()).toBe('a run writes at most 400 times');
  });

  it.each([
    'gh: You have exceeded a secondary rate limit (HTTP 403)',
    'gh: API rate limit exceeded for installation (HTTP 403)',
    'gh: was submitted too quickly (HTTP 422)',
    'gh: Too Many Requests (HTTP 429)',
    'gh: You have triggered an abuse detection mechanism (HTTP 403)',
  ])('writes nothing more after "%s"', (message) => {
    const { events, writes, send } = recorded();
    const refused = send(() => {
      throw new Error(message);
    });
    expect([refused, send()]).toEqual([false, false]);
    expect(events).toEqual([]);
    expect(writes.stopReason()).toContain(message);
  });

  it('passes every other failure on, and goes on writing', () => {
    const { send } = recorded();
    expect(() =>
      send(() => {
        throw new Error('gh: Validation Failed (HTTP 422)');
      }),
    ).toThrow('Validation Failed');
    expect(send()).toBe(true);
  });
});
