import type { Release, Semaphore } from '../../../shared/processes/memory/memory-lease.mts';

export type { Release, Semaphore };

function noRelease(): void {
  return undefined;
}

type Waiter = { readonly weight: number; readonly resolve: (release: Release) => void };

export function createWeightedSemaphore(capacity: number): Semaphore {
  let available = capacity;
  const waiting: Waiter[] = [];

  function release(weight: number): void {
    available += weight;
    drain();
  }

  function drain(): void {
    for (const waiter of [...waiting]) {
      if (waiter.weight > available) {
        return;
      }
      waiting.shift();
      available -= waiter.weight;
      waiter.resolve(() => {
        release(waiter.weight);
      });
    }
  }

  return {
    acquire(weight: number): Promise<Release> {
      if (weight === 0) {
        return Promise.resolve(() => undefined);
      }
      return new Promise((resolve) => {
        waiting.push({ weight, resolve });
        drain();
      });
    },
  };
}

/** Takes each weight from `first`, then from `second` when there is one; releases both together. */
export function chainedSemaphore(first: Semaphore, second: Semaphore | undefined): Semaphore {
  return {
    async acquire(weight: number): Promise<Release> {
      const releaseFirst = await first.acquire(weight);
      const releaseSecond = await (second?.acquire(weight) ?? Promise.resolve(noRelease));
      return () => {
        releaseSecond();
        releaseFirst();
      };
    },
  };
}
