import {
  type Release,
  type Semaphore,
  withdrawn,
} from '../../../shared/processes/memory/memory-lease.mts';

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

  function withdraw(waiter: Waiter): boolean {
    const index = waiting.indexOf(waiter);
    if (index === -1) {
      return false;
    }
    waiting.splice(index, 1);
    drain();
    return true;
  }

  return {
    acquire(weight: number, signal?: AbortSignal): Promise<Release> {
      if (signal?.aborted === true) {
        return Promise.reject(withdrawn());
      }
      if (weight === 0) {
        return Promise.resolve(noRelease);
      }
      return new Promise((resolve, reject) => {
        const onAbort = (): void => {
          if (withdraw(waiter)) {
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
        waiting.push(waiter);
        drain();
      });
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
