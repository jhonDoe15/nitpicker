import { noRelease } from '../../../shared/values/no-ops/no-ops.mts';
import {
  type ImmediateLease,
  type Release,
  type Semaphore,
  withdrawn,
} from '../../../shared/processes/memory/memory-lease.mts';

export type { ImmediateLease, Release, Semaphore };

type Waiter = { readonly weight: number; readonly resolve: (release: Release) => void };

type Revocable = { readonly weight: number; readonly revoke: () => void; revoked: boolean };

type Pool = {
  readonly capacity: number;
  available: number;
  readonly waiting: Waiter[];
  readonly revocable: Set<Revocable>;
};

function weightOf(leases: readonly Revocable[]): number {
  return leases.reduce((total, lease) => total + lease.weight, 0);
}

function revokeFor(pool: Pool, weight: number): void {
  const live = [...pool.revocable].filter((lease) => !lease.revoked);
  let kept = weightOf(live);
  for (const lease of live) {
    if (weight <= pool.capacity - kept) {
      return;
    }
    lease.revoked = true;
    kept -= lease.weight;
    lease.revoke();
  }
}

function grant(pool: Pool, weight: number): Release {
  pool.available -= weight;
  let held = true;
  return () => {
    if (held) {
      held = false;
      pool.available += weight;
      drain(pool);
    }
  };
}

function drain(pool: Pool): void {
  for (const waiter of [...pool.waiting]) {
    if (waiter.weight > pool.available) {
      revokeFor(pool, waiter.weight);
      return;
    }
    pool.waiting.shift();
    waiter.resolve(grant(pool, waiter.weight));
  }
}

function grantRevocable(pool: Pool, weight: number, onRevoke: () => void): Release {
  const release = grant(pool, weight);
  const lease: Revocable = { weight, revoke: onRevoke, revoked: false };
  pool.revocable.add(lease);
  return () => {
    pool.revocable.delete(lease);
    release();
  };
}

function withdraw(pool: Pool, waiter: Waiter): void {
  pool.waiting.splice(pool.waiting.indexOf(waiter), 1);
  drain(pool);
}

function enqueue(pool: Pool, weight: number, signal: AbortSignal | undefined): Promise<Release> {
  return new Promise((resolve, reject) => {
    function onAbort(): void {
      withdraw(pool, waiter);
      reject(withdrawn());
    }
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

export function createWeightedSemaphore(capacity: number): Semaphore & ImmediateLease {
  const pool: Pool = { capacity, available: capacity, waiting: [], revocable: new Set() };
  return {
    tryAcquire(weight: number, onRevoke: () => void): Promise<Release | undefined> {
      return Promise.resolve(
        weight <= pool.available ? grantRevocable(pool, weight, onRevoke) : undefined,
      );
    },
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
