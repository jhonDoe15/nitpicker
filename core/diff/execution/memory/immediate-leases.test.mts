import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  type MemoryBroker,
  MEMORY_BROKER_VARIABLE,
  leaseRequests,
  serveLedger,
  startMemoryBroker,
} from './memory-broker.mts';
import {
  type Release,
  brokerSemaphore,
} from '../../../../shared/processes/memory/memory-lease.mts';
import { createWeightedSemaphore } from '../capacity.mts';
import { earlierRequestsHandled } from './test-support/handled.mts';

const opened: MemoryBroker[] = [];

function keep(): void {
  return undefined;
}

function addressOf(started: MemoryBroker): string {
  opened.push(started);
  return started.environment[MEMORY_BROKER_VARIABLE] ?? '';
}

async function granted(request: Promise<Release>, state: { waited: boolean }): Promise<Release> {
  const release = await request;
  state.waited = true;
  return release;
}

afterEach(async () => {
  for (const started of opened.splice(0)) {
    await started.close();
  }
});

describe('immediate leases', () => {
  it('grants what is free at once, ahead of a request that waits for more', async () => {
    const memory = brokerSemaphore(addressOf(await startMemoryBroker(1000)));
    const releaseFirst = await memory.acquire(600);
    const state = { waited: false };
    const waiting = granted(memory.acquire(500), state);

    const immediate = await memory.tryAcquire(300, keep);
    expect(immediate).toBeTypeOf('function');
    expect(await memory.tryAcquire(200, keep)).toBeUndefined();
    expect(state.waited).toBe(false);

    releaseFirst();
    (await waiting)();
    expect(state.waited).toBe(true);
    immediate?.();
    const whole = await memory.tryAcquire(1000, keep);
    expect(whole).toBeTypeOf('function');
    whole?.();
  });

  it('refuses more than the ledger admits and grants nothing for no weight', async () => {
    const memory = brokerSemaphore(addressOf(await startMemoryBroker(1000)));

    expect(await memory.tryAcquire(1001, keep)).toBeUndefined();
    const none = await memory.tryAcquire(0, keep);
    expect(none).toBeTypeOf('function');
    none?.();
    expect(await memory.tryAcquire(1000, keep)).toBeTypeOf('function');
  });

  it('refuses every immediate lease of a ledger that cannot grant one', async () => {
    const weighted = createWeightedSemaphore(1000);
    const ledger = {
      semaphore: { acquire: weighted.acquire },
      capacity: 1000,
    };
    const memory = brokerSemaphore(addressOf(await serveLedger(ledger)));

    expect(await memory.tryAcquire(10, keep)).toBeUndefined();
  });

  it('gives an immediate lease of a local ledger back only once', async () => {
    const weighted = createWeightedSemaphore(100);
    const release = await weighted.tryAcquire(100, keep);
    expect(await weighted.tryAcquire(1, keep)).toBeUndefined();
    release?.();
    release?.();
    const again = await weighted.tryAcquire(100, keep);
    expect(again).toBeTypeOf('function');
    expect(await weighted.tryAcquire(1, keep)).toBeUndefined();
  });

  it('takes an immediate lease back when a waiting request needs it to fit', async () => {
    const memory = brokerSemaphore(addressOf(await startMemoryBroker(1000)));
    const revoked: string[] = [];
    const held = { release: (): void => undefined };
    const first = await memory.tryAcquire(300, () => {
      revoked.push('first');
      held.release();
    });
    held.release = first ?? held.release;
    const second = await memory.tryAcquire(200, () => {
      revoked.push('second');
    });

    (await memory.acquire(800))();
    expect(revoked).toEqual(['first']);
    second?.();
  });

  it('keeps immediate leases when giving them back would not let the waiting request in', async () => {
    const memory = brokerSemaphore(addressOf(await startMemoryBroker(1000)));
    const revoked: string[] = [];
    const running = await memory.acquire(800);
    const idle = await memory.tryAcquire(100, () => revoked.push('idle'));
    const waiting = memory.acquire(500);
    await earlierRequestsHandled(memory);
    expect(revoked).toEqual([]);

    running();
    (await waiting)();
    expect(revoked).toEqual([]);
    idle?.();
  });

  it('takes an immediate lease back when a resident lease holds what the waiting request lacks', async () => {
    const started = await startMemoryBroker(1000);
    const memory = brokerSemaphore(addressOf(started));
    const releaseResident = await started.resident?.acquireLasting(200);
    const revoked: string[] = [];
    const held = { release: keep };
    const idle = await memory.tryAcquire(200, () => {
      revoked.push('idle');
      held.release();
    });
    held.release = idle ?? keep;

    (await memory.acquire(800))();
    expect(revoked).toEqual(['idle']);
    releaseResident?.();
  });

  it('refuses an immediate lease that would keep a waiting request out for good', async () => {
    const started = await startMemoryBroker(1000);
    const memory = brokerSemaphore(addressOf(started));
    const releaseResident = await started.resident?.acquireLasting(200);
    const releaseRunning = await memory.acquire(300);
    const waiting = memory.acquire(700);

    expect(await memory.tryAcquire(200, keep)).toBeUndefined();
    const fits = await memory.tryAcquire(100, keep);
    expect(fits).toBeTypeOf('function');
    fits?.();
    releaseRunning();
    (await waiting)();
    releaseResident?.();
  });

  it('counts on getting back a job lease and a resident lease that has ended', async () => {
    const started = await startMemoryBroker(1000);
    const memory = brokerSemaphore(addressOf(started));
    (await started.resident?.acquireLasting(200))?.();
    const releaseJob = await started.resident?.acquire(200);
    const releaseRunning = await memory.acquire(300);
    const revoked: string[] = [];
    const idle = await memory.tryAcquire(200, () => revoked.push('idle'));
    const waiting = memory.acquire(700);
    await earlierRequestsHandled(memory);

    expect(revoked).toEqual([]);
    releaseJob?.();
    releaseRunning();
    (await waiting)();
    expect(revoked).toEqual([]);
    idle?.();
  });

  it('writes a grant before the revocation a release in the same read causes', async () => {
    const written: string[] = [];
    const socket = { destroyed: false, write: (text: string) => written.push(text) };
    const semaphore = createWeightedSemaphore(1000);
    const requests = leaseRequests(socket, { semaphore, capacity: 1000 });
    requests.handle('{"id":1,"acquire":200,"now":true}');
    await vi.waitFor(() => {
      expect(written).toEqual(['{"id":1}\n']);
    });
    const releaseRunning = await semaphore.acquire(500);
    requests.handle('{"id":2,"acquire":400}');
    void semaphore.acquire(950);

    requests.handle('{"id":3,"acquire":100,"now":true}');
    requests.handle('{"id":1,"release":true}');

    await vi.waitFor(() => {
      const aboutLast = written.filter((line) => line.startsWith('{"id":3'));
      expect(aboutLast).toEqual(['{"id":3}\n', '{"id":3,"revoke":true}\n']);
    });
    releaseRunning();
    requests.close();
  });

  it('does not tell a closed socket about a revoked immediate lease', async () => {
    const written: string[] = [];
    const socket = { destroyed: false, write: (text: string) => written.push(text) };
    const revokers: Array<() => void> = [];
    const ledger = {
      semaphore: {
        acquire: () => Promise.resolve(keep),
        tryAcquire: (_weight: number, revoke: () => void) => {
          revokers.push(revoke);
          return Promise.resolve(keep);
        },
      },
      capacity: 100,
    };
    const requests = leaseRequests(socket, ledger);

    requests.handle('{"id":1,"acquire":10,"now":true}');
    await vi.waitFor(() => {
      expect(written).toEqual(['{"id":1}\n']);
    });
    revokers[0]?.();
    socket.destroyed = true;
    revokers[0]?.();

    expect(written).toEqual(['{"id":1}\n', '{"id":1,"revoke":true}\n']);
  });

  it('gives back an immediate lease granted to a socket that closed meanwhile', async () => {
    const written: string[] = [];
    const socket = { destroyed: false, write: (text: string) => written.push(text) };
    const released: string[] = [];
    const ledger = {
      semaphore: {
        acquire: () => Promise.resolve(keep),
        tryAcquire: async () => {
          socket.destroyed = true;
          await Promise.resolve();
          return () => released.push('released');
        },
      },
      capacity: 100,
    };
    const requests = leaseRequests(socket, ledger);

    requests.handle('{"id":2,"acquire":10,"now":true}');

    await vi.waitFor(() => {
      expect(released).toEqual(['released']);
    });
    expect(written).toEqual([]);
  });
});
