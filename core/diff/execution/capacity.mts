import { noRelease } from '../../../shared/values/no-ops/no-ops.mts';
import {
  type ImmediateLease,
  type KeptLease,
  type LastingLease,
  type Release,
  type Semaphore,
  withdrawn,
} from '../../../shared/processes/memory/memory-lease.mts';

export type { ImmediateLease, KeptLease, LastingLease, Release, Semaphore };

type Waiter = {
  readonly weight: number;
  readonly lasting: boolean;
  readonly resolve: (release: Release) => void;
};

type Revocable = { readonly weight: number; readonly revoke: () => void; revoked: boolean };

type Pool = {
  readonly capacity: number;
  available: number;
  lasting: number;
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
    if (weight <= pool.capacity - pool.lasting - kept) {
      return;
    }
    lease.revoked = true;
    kept -= lease.weight;
    lease.revoke();
  }
}

function grant(pool: Pool, weight: number, lasting = false): Release {
  const lastingWeight = lasting ? weight : 0;
  pool.available -= weight;
  pool.lasting += lastingWeight;
  let held = true;
  return () => {
    if (held) {
      held = false;
      pool.available += weight;
      pool.lasting -= lastingWeight;
      drain(pool);
    }
  };
}

function drain(pool: Pool): void {
  const passed: Waiter[] = [];
  for (const waiter of pool.waiting.splice(0)) {
    if (waiter.weight > pool.available || (waiter.lasting && passed.length > 0)) {
      passed.push(waiter);
    } else {
      waiter.resolve(grant(pool, waiter.weight, waiter.lasting));
    }
  }
  for (const waiter of passed) {
    pool.waiting.push(waiter);
  }
  const [first] = passed;
  if (first !== undefined) {
    revokeFor(pool, first.weight);
  }
}

function leavesRoomForWaiting(pool: Pool, weight: number): boolean {
  const [first] = pool.waiting;
  const revocable = weightOf([...pool.revocable]);
  return first === undefined || first.weight <= pool.capacity - pool.lasting - revocable - weight;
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

type Asked = {
  readonly weight: number;
  readonly lasting: boolean;
  readonly signal: AbortSignal | undefined;
};

function enqueue(pool: Pool, { weight, lasting, signal }: Asked): Promise<Release> {
  return new Promise((resolve, reject) => {
    function onAbort(): void {
      withdraw(pool, waiter);
      reject(withdrawn());
    }
    const waiter: Waiter = {
      weight,
      lasting,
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

function requested(pool: Pool, asked: Asked): Promise<Release> {
  if (asked.signal?.aborted === true) {
    return Promise.reject(withdrawn());
  }
  return asked.weight === 0 ? Promise.resolve(noRelease) : enqueue(pool, asked);
}

export function createWeightedSemaphore(
  capacity: number,
): Semaphore & ImmediateLease & KeptLease & LastingLease {
  const pool: Pool = {
    capacity,
    available: capacity,
    lasting: 0,
    waiting: [],
    revocable: new Set(),
  };
  return {
    tryAcquireKept(weight: number): Promise<Release | undefined> {
      return Promise.resolve(weight <= pool.available ? grant(pool, weight) : undefined);
    },
    tryAcquire(weight: number, onRevoke: () => void): Promise<Release | undefined> {
      return Promise.resolve(
        weight <= pool.available && leavesRoomForWaiting(pool, weight)
          ? grantRevocable(pool, weight, onRevoke)
          : undefined,
      );
    },
    acquire(weight: number, signal?: AbortSignal): Promise<Release> {
      return requested(pool, { weight, lasting: false, signal });
    },
    acquireLasting(weight: number, signal?: AbortSignal): Promise<Release> {
      return requested(pool, { weight, lasting: true, signal });
    },
  };
}

type Chained = Semaphore & Partial<KeptLease>;

async function keptInBoth(
  first: Chained,
  second: Chained | undefined,
  weight: number,
): Promise<Release | undefined> {
  const releaseFirst = await first.tryAcquireKept?.(weight);
  if (releaseFirst === undefined || second === undefined) {
    return releaseFirst;
  }
  const releaseSecond = await second.tryAcquireKept?.(weight);
  if (releaseSecond === undefined) {
    releaseFirst();
    return undefined;
  }
  return () => {
    releaseSecond();
    releaseFirst();
  };
}

/** Takes each weight from `first`, then from `second` when there is one; releases both together. */
export function chainedSemaphore(
  first: Chained,
  second: Chained | undefined,
): Semaphore & KeptLease {
  return {
    tryAcquireKept: (weight: number) => keptInBoth(first, second, weight),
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
