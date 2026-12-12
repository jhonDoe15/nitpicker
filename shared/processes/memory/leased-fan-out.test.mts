import { describe, expect, it } from 'vitest';
import { leasedFanOut } from './leased-fan-out.mts';
import { type Release, type Semaphore, pendingLease } from './memory-lease.mts';

type Gate = { readonly done: Promise<void>; readonly open: () => void };

function gate(): Gate {
  let open = (): void => undefined;
  const done = new Promise<void>((resolve) => {
    open = resolve;
  });
  return { done, open };
}

type Ledger = Semaphore & { readonly asked: number[]; readonly grant: () => void; held: number };

function manualLedger(): Ledger {
  const pending: ((release: Release) => void)[] = [];
  const ledger: Ledger = {
    asked: [],
    held: 0,
    acquire(weight) {
      ledger.asked.push(weight);
      return new Promise((resolve) => pending.push(resolve));
    },
    grant() {
      ledger.held += 1;
      pending.shift()?.(() => {
        ledger.held -= 1;
      });
    },
  };
  return ledger;
}

function settle(): Promise<void> {
  return new Promise((resolve) => setImmediate(resolve));
}

describe('leased fan-out', () => {
  it('starts every work at once when no ledger is served', async () => {
    const run = leasedFanOut(undefined, 1536);
    const gates = [gate(), gate(), gate()];
    const started: number[] = [];
    const works = gates.map((each, index) =>
      run(async () => {
        started.push(index);
        await each.done;
        return index;
      }),
    );
    await settle();
    expect(started).toEqual([0, 1, 2]);
    gates.forEach((each) => {
      each.open();
    });
    await expect(Promise.all(works)).resolves.toEqual([0, 1, 2]);
  });

  it('runs the first work on its own memory and leases memory for the others, one ask at a time', async () => {
    const ledger = manualLedger();
    const run = leasedFanOut(ledger, 1536);
    const gates = [gate(), gate(), gate()];
    const started: number[] = [];
    const works = gates.map((each, index) =>
      run(async () => {
        started.push(index);
        await each.done;
      }),
    );
    await settle();
    expect(started).toEqual([0]);
    expect(ledger.asked).toEqual([1536]);

    ledger.grant();
    await settle();
    expect(started).toEqual([0, 1]);
    expect(ledger.asked).toEqual([1536, 1536]);

    gates[1]?.open();
    await settle();
    expect(ledger.held).toBe(0);

    gates[0]?.open();
    await settle();
    expect(started).toEqual([0, 1, 2]);

    ledger.grant();
    await settle();
    expect(ledger.held).toBe(0);
    gates[2]?.open();
    await Promise.all(works);
  });

  it('hands the own memory on and gives back a lease that came too late', async () => {
    const ledger = manualLedger();
    const run = leasedFanOut(ledger, 100);
    const first = gate();
    const second = gate();
    const started: string[] = [];
    const firstWork = run(async () => {
      started.push('first');
      await first.done;
    });
    const secondWork = run(async () => {
      started.push('second');
      await second.done;
    });
    await settle();
    first.open();
    await firstWork;
    await settle();
    expect(started).toEqual(['first', 'second']);

    ledger.grant();
    await settle();
    expect(ledger.held).toBe(0);
    second.open();
    await secondWork;

    const third = run(() => Promise.resolve('third'));
    await expect(third).resolves.toBe('third');
    expect(ledger.asked).toHaveLength(1);
  });

  it('frees its turn when a work fails', async () => {
    const ledger = manualLedger();
    const run = leasedFanOut(ledger, 100);
    await expect(run(() => Promise.reject(new Error('lint failed')))).rejects.toThrow(
      'lint failed',
    );
    await expect(run(() => Promise.resolve(1))).resolves.toBe(1);
    expect(ledger.asked).toEqual([]);
  });
});

describe('pending lease', () => {
  it('keeps a late grant until released, and drops one that comes after the release', async () => {
    const ledger = manualLedger();
    const kept = pendingLease(ledger, 300);
    ledger.grant();
    await settle();
    expect(ledger.held).toBe(1);
    kept();
    kept();
    expect(ledger.held).toBe(0);

    const dropped = pendingLease(ledger, 300);
    dropped();
    ledger.grant();
    await settle();
    expect(ledger.held).toBe(0);
    expect(ledger.asked).toEqual([300, 300]);
  });
});
