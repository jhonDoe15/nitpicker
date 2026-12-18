import { afterEach, describe, expect, it, vi } from 'vitest';
import type { Reservation } from './reservation.mts';
import { watchSize } from './size-watch.mts';

function recorded(): Reservation & { readonly events: string[] } {
  const events: string[] = [];
  return {
    events,
    resize: (measured, held) => {
      events.push(`resize ${String(measured)} ${String(held)}`);
    },
    release: () => {
      events.push('release');
    },
  };
}

afterEach(() => {
  vi.useRealTimers();
});

describe('size watch', () => {
  it('resizes on every tick with what the calls hold, and stops once stopped', () => {
    vi.useFakeTimers();
    const reservation = recorded();
    const stop = watchSize({
      pid: 7,
      reservation,
      measure: (pid) => pid * 100,
      everyMs: 10,
      heldByCalls: () => 5,
    });
    vi.advanceTimersByTime(25);
    stop();
    vi.advanceTimersByTime(50);
    expect(reservation.events).toEqual(['resize 700 5', 'resize 700 5', 'release']);
  });

  it('only gives the lease back for an engine that never got a process', () => {
    vi.useFakeTimers();
    const reservation = recorded();
    const stop = watchSize({
      pid: undefined,
      reservation,
      measure: () => 1,
      everyMs: 10,
      heldByCalls: () => 0,
    });
    vi.advanceTimersByTime(50);
    stop();
    expect(reservation.events).toEqual(['release']);
  });
});
