import { type Release, type Semaphore, sharedMemoryOf } from './memory-lease.mts';

type Environment = Readonly<Record<string, string | undefined>>;

export type FanOut = <Value>(work: () => Promise<Value>) => Promise<Value>;

type Turn = { readonly take: (release: Release) => boolean };

function runAll<Value>(work: () => Promise<Value>): Promise<Value> {
  return work();
}

async function inTurn<Value>(turn: Promise<Release>, work: () => Promise<Value>): Promise<Value> {
  const release = await turn;
  try {
    return await work();
  } finally {
    release();
  }
}

/**
 * Runs the works of one step that wants several processes at once. The first process runs on
 * the memory the step was admitted with; every further process at the same time first takes
 * `megabytes` from `leases`, the run's memory ledger, so it waits while other steps hold that
 * memory. Without a ledger every work starts at once.
 */
export function leasedFanOut(leases: Semaphore | undefined, megabytes: number): FanOut {
  if (leases === undefined) {
    return runAll;
  }
  const ledger = leases;
  let ownHeld = false;
  const waiting: Turn[] = [];
  function releaseOwn(): void {
    for (let next = waiting.shift(); next !== undefined; next = waiting.shift()) {
      if (next.take(releaseOwn)) {
        return;
      }
    }
    ownHeld = false;
  }
  function turn(): Promise<Release> {
    if (!ownHeld) {
      ownHeld = true;
      return Promise.resolve(releaseOwn);
    }
    return new Promise((resolve) => {
      let settled = false;
      const waiter: Turn = {
        take: (release) => {
          if (settled) {
            return false;
          }
          settled = true;
          resolve(release);
          return true;
        },
      };
      waiting.push(waiter);
      void ledger.acquire(megabytes).then((release) => {
        if (!waiter.take(release)) {
          release();
          return;
        }
        waiting.splice(waiting.indexOf(waiter), 1);
      });
    });
  }
  return (work) => inTurn(turn(), work);
}

/** The fan-out of a step started by the analyzer scheduler, leasing from the ledger it serves. */
export function stepFanOut(environment: Environment, megabytes: number): FanOut {
  return leasedFanOut(sharedMemoryOf(environment), megabytes);
}
