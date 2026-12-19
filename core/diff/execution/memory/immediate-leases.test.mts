import { afterEach, describe, expect, it } from 'vitest';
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

const opened: MemoryBroker[] = [];

function keep(): void {
  return undefined;
}

function addressOf(started: MemoryBroker): string {
  opened.push(started);
  return started.environment[MEMORY_BROKER_VARIABLE] ?? '';
}

function settle(): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, 50));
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
    await settle();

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
    await settle();
    expect(revoked).toEqual([]);

    running();
    (await waiting)();
    expect(revoked).toEqual([]);
    idle?.();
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
    await settle();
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
    await settle();

    expect(released).toEqual(['released']);
    expect(written).toEqual([]);
  });
});
