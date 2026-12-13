import { type Release, type Semaphore, sharedMemoryOf } from './memory-lease.mts';

type Environment = Readonly<Record<string, string | undefined>>;

export type FanOut = <Value>(work: () => Promise<Value>) => Promise<Value>;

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
 * memory. Only one lease is asked for at a time, so a step never queues more requests in the
 * ledger than it can use, and the request is withdrawn once the step's own memory has taken
 * every waiting work: a request left in the ledger would hold the step's process open until
 * the ledger grants it, while the steps ahead of it wait for this step to end. Without a
 * ledger every work starts at once.
 */
export function leasedFanOut(leases: Semaphore | undefined, megabytes: number): FanOut {
  if (leases === undefined) {
    return runAll;
  }
  const ledger = leases;
  let ownHeld = false;
  let asking: AbortController | undefined;
  const waiting: ((release: Release) => void)[] = [];
  function askLedger(): void {
    if (asking !== undefined || waiting.length === 0) {
      return;
    }
    const ask = new AbortController();
    asking = ask;
    void ledger.acquire(megabytes, ask.signal).then(
      (release) => {
        if (asking !== ask) {
          release();
          return;
        }
        asking = undefined;
        const next = waiting.shift();
        if (next === undefined) {
          release();
          return;
        }
        next(release);
        askLedger();
      },
      () => {
        if (asking === ask) {
          asking = undefined;
          askLedger();
        }
      },
    );
  }
  function withdrawAsk(): void {
    if (waiting.length === 0) {
      asking?.abort();
      asking = undefined;
    }
  }
  function releaseOwn(): void {
    const next = waiting.shift();
    if (next === undefined) {
      ownHeld = false;
      return;
    }
    withdrawAsk();
    next(releaseOwn);
  }
  function turn(): Promise<Release> {
    if (!ownHeld) {
      ownHeld = true;
      return Promise.resolve(releaseOwn);
    }
    return new Promise((resolve) => {
      waiting.push(resolve);
      askLedger();
    });
  }
  return (work) => inTurn(turn(), work);
}

/** The fan-out of a step started by the analyzer scheduler, leasing from the ledger it serves. */
export function stepFanOut(environment: Environment, megabytes: number): FanOut {
  return leasedFanOut(sharedMemoryOf(environment), megabytes);
}
