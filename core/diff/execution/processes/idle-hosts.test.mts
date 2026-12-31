import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { ImmediateLease, Release } from '../../../../shared/processes/memory/memory-lease.mts';
import {
  type IdleHost,
  endIdleHosts,
  forgetIdleHost,
  idleHostCount,
  keepIdleHosts,
  endJob,
  startJob,
  shelveHost,
  takeIdleHost,
} from './idle-hosts.mts';

type FakeHost = IdleHost & { readonly ended: () => boolean; readonly refs: boolean[] };

function fakeHost(
  key: string,
  idleExitMs = 1_000,
  megabytes = 100,
  done: readonly string[] = [],
): FakeHost {
  const seen = { ended: false };
  const refs: boolean[] = [];
  return {
    key,
    doneWork: new Set(done),
    idleExitMs,
    residentMegabytes: () => megabytes,
    referenced: (referenced) => {
      refs.push(referenced);
    },
    end: () => {
      seen.ended = true;
    },
    ended: () => seen.ended,
    refs,
  };
}

type Ledger = ImmediateLease & {
  readonly held: () => number;
  readonly asked: number[];
  readonly revokers: (() => void)[];
};

function ledger(capacity: number, answer: 'at once' | 'never' = 'at once'): Ledger {
  const state = { held: 0 };
  const asked: number[] = [];
  const revokers: (() => void)[] = [];
  return {
    asked,
    revokers,
    held: () => state.held,
    tryAcquire(weight: number, onRevoke: () => void): Promise<Release | undefined> {
      revokers.push(onRevoke);
      asked.push(weight);
      if (answer === 'never') {
        return new Promise(() => undefined);
      }
      if (state.held + weight > capacity) {
        return Promise.resolve(undefined);
      }
      state.held += weight;
      let held = true;
      return Promise.resolve(() => {
        if (held) {
          held = false;
          state.held -= weight;
        }
      });
    },
  };
}

type Pending = ImmediateLease & {
  readonly answers: ((release: Release | undefined) => void)[];
  readonly revokers: (() => void)[];
};

function pendingLedger(): Pending {
  const answers: ((release: Release | undefined) => void)[] = [];
  const revokers: (() => void)[] = [];
  return {
    answers,
    revokers,
    tryAcquire(_weight: number, onRevoke: () => void): Promise<Release | undefined> {
      revokers.push(onRevoke);
      return new Promise((resolve) => {
        answers.push(resolve);
      });
    },
  };
}

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  endIdleHosts();
  keepIdleHosts(undefined);
  endJob();
  vi.useRealTimers();
});

describe('idle hosts of one process', () => {
  it('ends an idle host after its own idle exit when nothing keeps hosts', () => {
    const host = fakeHost('a', 1_000);
    shelveHost(host);
    vi.advanceTimersByTime(999);
    expect(host.ended()).toBe(false);
    vi.advanceTimersByTime(1);
    expect([host.ended(), idleHostCount()]).toEqual([true, 0]);
  });

  it('hands out the host that went idle first for a key, referenced again', () => {
    const [first, second, other] = [fakeHost('a'), fakeHost('a'), fakeHost('b')];
    for (const host of [first, second, other]) {
      shelveHost(host);
    }
    expect(takeIdleHost('a', 'work')).toBe(first);
    expect(first.refs).toEqual([false, true]);
    expect(takeIdleHost('a', 'work')).toBe(second);
    expect(takeIdleHost('a', 'work')).toBeUndefined();
    vi.advanceTimersByTime(5_000);
    expect([first.ended(), second.ended(), other.ended()]).toEqual([false, false, true]);
  });

  it('prefers a host that has done the same work, but never one of another key', () => {
    const doing = (key: string, ...done: string[]): FakeHost => fakeHost(key, 1_000, 100, done);
    const [other, elsewhere, lint, format] = [
      doing('a', 'test'),
      doing('b', 'format'),
      doing('a', 'lint', 'format'),
      doing('a', 'format'),
    ];
    for (const host of [other, elsewhere, lint, format]) {
      shelveHost(host);
    }
    const taken = ['format', 'format', 'format', 'format'].map((work) => takeIdleHost('a', work));
    expect(
      taken.map((host) => [other, elsewhere, lint, format].findIndex((one) => one === host)),
    ).toEqual([2, 3, 0, -1]);
  });

  it('keeps idle hosts for the whole of a job and ends them a while after it', () => {
    keepIdleHosts({ maxIdle: 4, lingerMs: 5_000, memory: undefined });
    startJob();
    const host = fakeHost('a', 1_000);
    shelveHost(host);
    vi.advanceTimersByTime(60_000);
    expect(host.ended()).toBe(false);
    endJob();
    vi.advanceTimersByTime(4_999);
    expect(host.ended()).toBe(false);
    startJob();
    vi.advanceTimersByTime(60_000);
    expect(host.ended()).toBe(false);
    endJob();
    vi.advanceTimersByTime(5_000);
    expect(host.ended()).toBe(true);
  });

  it('keeps at most maxIdle hosts and ends the oldest to make room', () => {
    keepIdleHosts({ maxIdle: 2, lingerMs: 5_000, memory: undefined });
    const hosts = [fakeHost('a'), fakeHost('b'), fakeHost('c')];
    for (const host of hosts) {
      shelveHost(host);
    }
    expect(hosts.map((host) => host.ended())).toEqual([true, false, false]);
    expect(idleHostCount()).toBe(2);
    keepIdleHosts({ maxIdle: 1, lingerMs: 5_000, memory: undefined });
    expect(hosts.map((host) => host.ended())).toEqual([true, true, false]);
  });

  it('ends a host at once when no host may stay idle', () => {
    keepIdleHosts({ maxIdle: 0, lingerMs: 5_000, memory: undefined });
    const host = fakeHost('a');
    shelveHost(host);
    expect([host.ended(), idleHostCount()]).toEqual([true, 0]);
  });

  it('holds a lease of each idle host resident size and gives it back when the host is taken', async () => {
    const memory = ledger(1_000);
    keepIdleHosts({ maxIdle: 4, lingerMs: 5_000, memory });
    shelveHost(fakeHost('a', 1_000, 300));
    shelveHost(fakeHost('b', 1_000, 200));
    await vi.advanceTimersByTimeAsync(0);
    expect([memory.asked, memory.held()]).toEqual([[300, 200], 500]);
    takeIdleHost('a', 'work');
    expect(memory.held()).toBe(200);
    endIdleHosts();
    expect(memory.held()).toBe(0);
  });

  it('ends an idle host whose resident size does not get free within a second', async () => {
    const memory = ledger(250);
    keepIdleHosts({ maxIdle: 4, lingerMs: 5_000, memory });
    const kept = fakeHost('a', 1_000, 200);
    const refused = fakeHost('b', 1_000, 200);
    shelveHost(kept);
    shelveHost(refused);
    await vi.advanceTimersByTimeAsync(999);
    expect(refused.ended()).toBe(false);
    await vi.advanceTimersByTimeAsync(1);
    expect([kept.ended(), refused.ended(), memory.held(), idleHostCount()]).toEqual([
      false,
      true,
      200,
      1,
    ]);
  });

  it('keeps a refused host that gets its lease once the memory of a finished task is free', async () => {
    const memory = ledger(250);
    keepIdleHosts({ maxIdle: 4, lingerMs: 5_000, memory });
    startJob();
    const finishedTask = await memory.tryAcquire(200, () => undefined);
    const host = fakeHost('a', 1_000, 200);
    shelveHost(host);
    await vi.advanceTimersByTimeAsync(0);
    finishedTask?.();
    await vi.advanceTimersByTimeAsync(50);
    expect([host.ended(), memory.held()]).toEqual([false, 200]);
    await vi.advanceTimersByTimeAsync(5_000);
    expect([host.ended(), memory.asked]).toEqual([false, [200, 200, 200]]);
  });

  it('ends a refused host at once when too much idle memory has no lease', async () => {
    keepIdleHosts({ maxIdle: 4, lingerMs: 5_000, memory: ledger(100) });
    const hosts = [250, 250, 250].map((size) => fakeHost('a', 1_000, size));
    for (const host of hosts) {
      shelveHost(host);
      await vi.advanceTimersByTimeAsync(0);
    }
    expect(hosts.map((host) => host.ended())).toEqual([false, false, true]);
  });

  it('stops asking for a refused host that was taken', async () => {
    const memory = ledger(100);
    keepIdleHosts({ maxIdle: 4, lingerMs: 5_000, memory });
    const host = fakeHost('a', 1_000, 200);
    shelveHost(host);
    await vi.advanceTimersByTimeAsync(0);
    expect(takeIdleHost('a', 'work')).toBe(host);
    await vi.advanceTimersByTimeAsync(5_000);
    expect([host.ended(), memory.asked]).toEqual([false, [200]]);
  });

  it('ends an idle host whose lease gets no answer', async () => {
    keepIdleHosts({ maxIdle: 4, lingerMs: 5_000, memory: ledger(1_000, 'never') });
    const host = fakeHost('a', 1_000, 200);
    shelveHost(host);
    await vi.advanceTimersByTimeAsync(999);
    expect(host.ended()).toBe(false);
    await vi.advanceTimersByTimeAsync(1);
    expect([host.ended(), idleHostCount()]).toEqual([true, 0]);
  });

  it('gives back the lease of a host that closed while idle', async () => {
    const memory = ledger(1_000);
    keepIdleHosts({ maxIdle: 4, lingerMs: 5_000, memory });
    const host = fakeHost('a', 1_000, 300);
    shelveHost(host);
    await vi.advanceTimersByTimeAsync(0);
    forgetIdleHost(host);
    expect([memory.held(), idleHostCount(), host.ended()]).toEqual([0, 0, false]);
  });

  it('ends an idle host whose lease the ledger takes back', async () => {
    const memory = ledger(1_000);
    keepIdleHosts({ maxIdle: 4, lingerMs: 5_000, memory });
    startJob();
    const host = fakeHost('a', 1_000, 300);
    shelveHost(host);
    await vi.advanceTimersByTimeAsync(0);
    memory.revokers[0]?.();
    expect([host.ended(), memory.held(), idleHostCount()]).toEqual([true, 0, 0]);
  });

  it('leaves a host that was taken alone when its lease is taken back later', async () => {
    const memory = ledger(1_000);
    keepIdleHosts({ maxIdle: 4, lingerMs: 5_000, memory });
    const host = fakeHost('a', 1_000, 300);
    shelveHost(host);
    await vi.advanceTimersByTimeAsync(0);
    takeIdleHost('a', 'work');
    memory.revokers[0]?.();
    expect([host.ended(), idleHostCount()]).toEqual([false, 0]);
  });

  it('does not end a host that was taken while its lease request got no answer', async () => {
    keepIdleHosts({ maxIdle: 4, lingerMs: 5_000, memory: ledger(1_000, 'never') });
    const host = fakeHost('a', 1_000, 200);
    shelveHost(host);
    takeIdleHost('a', 'work');
    await vi.advanceTimersByTimeAsync(1_000);
    expect([host.ended(), idleHostCount()]).toEqual([false, 0]);
  });

  it('leaves a host that was taken alone when its lease is refused afterwards', async () => {
    const memory = pendingLedger();
    keepIdleHosts({ maxIdle: 4, lingerMs: 5_000, memory });
    const host = fakeHost('a', 1_000, 200);
    shelveHost(host);
    takeIdleHost('a', 'work');
    memory.answers[0]?.(undefined);
    await vi.advanceTimersByTimeAsync(0);
    expect([host.ended(), idleHostCount()]).toEqual([false, 0]);
  });

  it('gives back a lease granted after its host was taken', async () => {
    const memory = pendingLedger();
    keepIdleHosts({ maxIdle: 4, lingerMs: 5_000, memory });
    const host = fakeHost('a', 1_000, 200);
    const released: string[] = [];
    shelveHost(host);
    takeIdleHost('a', 'work');
    memory.answers[0]?.(() => released.push('released'));
    await vi.advanceTimersByTimeAsync(0);
    expect([released, host.ended()]).toEqual([['released'], false]);
  });

  it('ends the hosts that remain when ending one host takes another away', () => {
    const second = fakeHost('b');
    const first: FakeHost = {
      ...fakeHost('a'),
      end: () => {
        forgetIdleHost(second);
      },
    };
    shelveHost(first);
    shelveHost(second);
    endIdleHosts();
    expect([second.ended(), idleHostCount()]).toEqual([true, 0]);
  });

  it('forgets a host that is not idle without touching the others', () => {
    const idle = fakeHost('a');
    shelveHost(idle);
    forgetIdleHost(fakeHost('b'));
    expect(idleHostCount()).toBe(1);
  });
});
