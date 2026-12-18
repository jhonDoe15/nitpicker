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

type Ledger = Semaphore & {
  readonly asked: number[];
  readonly grant: () => void;
  held: number;
  withdrawn: number;
};

function manualLedger({ ignoresAbort = false, failures = 0 } = {}): Ledger {
  let failing = failures;
  const pending: ((release: Release) => void)[] = [];
  const ledger: Ledger = {
    asked: [],
    held: 0,
    withdrawn: 0,
    acquire(weight, signal) {
      ledger.asked.push(weight);
      if (failing > 0) {
        failing -= 1;
        return Promise.reject(new Error('ledger failed'));
      }
      return new Promise((resolve, reject) => {
        pending.push(resolve);
        if (!ignoresAbort) {
          signal?.addEventListener('abort', () => {
            pending.splice(pending.indexOf(resolve), 1);
            ledger.withdrawn += 1;
            reject(new Error('withdrawn'));
          });
        }
      });
    },
    grant() {
      ledger.held += 1;
      const granted = pending.shift();
      if (granted === undefined) {
        ledger.held -= 1;
        return;
      }
      granted(() => {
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
    for (const each of gates) {
      each.open();
    }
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

  it('withdraws its ask once its own memory has taken every waiting work', async () => {
    const ledger = manualLedger();
    const run = leasedFanOut(ledger, 100);
    const first = gate();
    const firstWork = run(() => first.done);
    const secondWork = run(() => Promise.resolve('second'));
    await settle();
    expect(ledger.asked).toEqual([100]);

    first.open();
    await firstWork;
    await expect(secondWork).resolves.toBe('second');
    expect(ledger.withdrawn).toBe(1);

    const fifth = gate();
    const sixth = gate();
    const works = [run(() => fifth.done), run(() => sixth.done)];
    await settle();
    expect(ledger.asked).toEqual([100, 100]);
    ledger.grant();
    await settle();
    expect(ledger.held).toBe(1);
    fifth.open();
    sixth.open();
    await Promise.all(works);
    expect(ledger.held).toBe(0);
  });

  it('keeps its ask while works are still waiting after the own memory is handed on', async () => {
    const ledger = manualLedger();
    const run = leasedFanOut(ledger, 100);
    const gates = [gate(), gate(), gate()];
    const works = gates.map((each) => run(() => each.done));
    await settle();

    gates[0]?.open();
    await settle();
    expect(ledger.withdrawn).toBe(0);

    ledger.grant();
    gates[1]?.open();
    gates[2]?.open();
    await Promise.all(works);
    expect(ledger.held).toBe(0);
  });

  it('gives back a lease that a ledger grants after the ask was withdrawn', async () => {
    const ledger = manualLedger({ ignoresAbort: true });
    const run = leasedFanOut(ledger, 100);
    const first = gate();
    const works = [run(() => first.done), run(() => Promise.resolve('second'))];
    await settle();

    first.open();
    await Promise.all(works);
    ledger.grant();
    await settle();

    expect(ledger.held).toBe(0);
  });

  it('asks again when the ledger refuses a lease', async () => {
    const ledger = manualLedger({ failures: 1 });
    const run = leasedFanOut(ledger, 100);
    const first = gate();
    const second = gate();
    const works = [run(() => first.done), run(() => second.done)];
    await settle();

    ledger.grant();
    await settle();
    first.open();
    second.open();
    await Promise.all(works);

    expect(ledger.asked).toEqual([100, 100]);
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

  it('gives back a grant that a ledger makes after the lease was released', async () => {
    const ledger = manualLedger({ ignoresAbort: true });
    const dropped = pendingLease(ledger, 300);
    dropped();
    ledger.grant();
    await settle();

    expect(ledger.held).toBe(0);
  });
});
