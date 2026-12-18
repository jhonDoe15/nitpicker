import { noRelease } from '../../../shared/values/no-ops/no-ops.mts';
import {
  type Release,
  type Semaphore,
  withdrawn,
} from '../../../shared/processes/memory/memory-lease.mts';

export type { Release, Semaphore };

type Waiter = { readonly weight: number; readonly resolve: (release: Release) => void };

type Pool = { available: number; readonly waiting: Waiter[] };

function drain(pool: Pool): void {
  for (const waiter of [...pool.waiting]) {
    if (waiter.weight > pool.available) {
      return;
    }
    pool.waiting.shift();
    pool.available -= waiter.weight;
    waiter.resolve(() => {
      pool.available += waiter.weight;
      drain(pool);
    });
  }
}

function withdraw(pool: Pool, waiter: Waiter): boolean {
  const index = pool.waiting.indexOf(waiter);
  if (index === -1) {
    return false;
  }
  pool.waiting.splice(index, 1);
  drain(pool);
  return true;
}

function enqueue(pool: Pool, weight: number, signal: AbortSignal | undefined): Promise<Release> {
  return new Promise((resolve, reject) => {
    const onAbort = (): void => {
      if (withdraw(pool, waiter)) {
        reject(withdrawn());
      }
    };
    const waiter: Waiter = {
      weight,
      resolve: (granted) => {
        signal?.removeEventListener('abort', onAbort);
        resolve(granted);
      },
    };
    signal?.addEventListener('abort', onAbort, { once: true });
    pool.waiting.push(waiter);
    drain(pool);
  });
}

export function createWeightedSemaphore(capacity: number): Semaphore {
  const pool: Pool = { available: capacity, waiting: [] };
  return {
    acquire(weight: number, signal?: AbortSignal): Promise<Release> {
      if (signal?.aborted === true) {
        return Promise.reject(withdrawn());
      }
      if (weight === 0) {
        return Promise.resolve(noRelease);
      }
      return enqueue(pool, weight, signal);
    },
  };
}

/** Takes each weight from `first`, then from `second` when there is one; releases both together. */
export function chainedSemaphore(first: Semaphore, second: Semaphore | undefined): Semaphore {
  return {
    async acquire(weight: number, signal?: AbortSignal): Promise<Release> {
      const releaseFirst = await first.acquire(weight, signal);
      let releaseSecond: Release;
      try {
        releaseSecond = await (second?.acquire(weight, signal) ?? Promise.resolve(noRelease));
      } catch (error) {
        releaseFirst();
        throw error;
      }
      return () => {
        releaseSecond();
        releaseFirst();
      };
    },
  };
}
