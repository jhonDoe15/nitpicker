import { afterEach, describe, expect, it } from 'vitest';
import {
  type BrokerSemaphore,
  brokerSemaphore,
} from '../../../../shared/processes/memory/memory-lease.mts';
import { chainedSemaphore, createWeightedSemaphore } from '../capacity.mts';
import {
  type Ledger,
  MEMORY_BROKER_VARIABLE,
  type MemoryBroker,
  serveLedger,
  startMemoryBroker,
} from './memory-broker.mts';

const opened: MemoryBroker[] = [];

afterEach(async () => {
  for (const broker of opened.splice(0)) {
    await broker.close();
  }
});

async function clientOf(ledger: Ledger): Promise<BrokerSemaphore> {
  const broker = await serveLedger(ledger);
  opened.push(broker);
  return brokerSemaphore(broker.environment[MEMORY_BROKER_VARIABLE] ?? '');
}

describe('kept leases', () => {
  it('come from the ledger a scheduler serves to its analyzers', async () => {
    const semaphore = chainedSemaphore(createWeightedSemaphore(1000), undefined);
    const memory = await clientOf({ semaphore, capacity: 1000 });
    const lease = await memory.tryAcquireKept(700);

    expect(lease).toBeTypeOf('function');
    expect(await memory.tryAcquireKept(400)).toBeUndefined();
    lease?.();
    expect(await memory.tryAcquireKept(1000)).toBeTypeOf('function');
  });

  it('take from both chained ledgers or from neither', async () => {
    const [own, shared] = [createWeightedSemaphore(1000), createWeightedSemaphore(500)];
    const chained = chainedSemaphore(own, shared);
    const lease = await chained.tryAcquireKept(400);

    expect(lease).toBeTypeOf('function');
    expect(await chained.tryAcquireKept(200)).toBeUndefined();
    expect(await own.tryAcquireKept(600)).toBeTypeOf('function');
    lease?.();
    expect(await own.tryAcquireKept(400)).toBeTypeOf('function');
    expect(await shared.tryAcquireKept(500)).toBeTypeOf('function');
  });

  it('are refused by a chained ledger that grants none', async () => {
    const acquire = createWeightedSemaphore(1000).acquire;

    expect(await chainedSemaphore({ acquire }, undefined).tryAcquireKept(1)).toBeUndefined();
  });

  it('let a job go ahead of a waiting one, but never a lease that stays for the run', async () => {
    const ledger = createWeightedSemaphore(1000);
    const release = await ledger.acquire(600);
    const order: string[] = [];
    async function noted(name: string, granted: Promise<unknown>): Promise<void> {
      await granted;
      order.push(name);
    }
    const large = noted('large job', ledger.acquire(800));
    const resident = noted('resident', ledger.acquireLasting(100));
    const small = await ledger.acquire(300);
    order.push('small job');
    small();
    release();
    await Promise.all([large, resident]);

    expect(order).toEqual(['small job', 'large job', 'resident']);
  });

  it('are never asked back, so a request that needs the memory waits for them', async () => {
    const ledger = createWeightedSemaphore(1000);
    const lease = await ledger.tryAcquireKept(600);
    const order: string[] = [];
    const idle = await ledger.tryAcquire(100, () => {
      order.push('idle host asked back');
      idle?.();
    });
    const waiting = ledger.acquire(1000);
    order.push('kept lease ends');
    lease?.();
    await waiting;
    order.push('granted');

    expect(order).toEqual(['idle host asked back', 'kept lease ends', 'granted']);
  });

  it('are refused above what the ledger admits and when no ledger answers', async () => {
    const semaphore = createWeightedSemaphore(1000);
    const memory = await clientOf({ semaphore, capacity: 1000, resident: { megabytes: 800 } });
    const gone = brokerSemaphore('/nonexistent/nitpicker.sock');

    expect(await memory.tryAcquireKept(300)).toBeUndefined();
    expect(await gone.tryAcquireKept(1)).toBeUndefined();
    expect(await gone.tryAcquireKept(1)).toBeUndefined();
  });
});

it('revokes each local idle lease once when a full-size job arrives', async () => {
  const broker = await startMemoryBroker(400);
  opened.push(broker);
  const revoked: number[] = [];
  for (const id of [1, 2, 3, 4]) {
    const release = await broker.idle?.tryAcquire(100, () => {
      revoked.push(id);
      release?.();
    });
    expect(release).toBeTypeOf('function');
  }
  const release = await broker.resident?.acquire(400);
  release?.();
  expect(revoked).toEqual([1, 2, 3, 4]);
});
