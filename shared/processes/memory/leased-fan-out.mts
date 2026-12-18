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

type Fan = {
  readonly ledger: Semaphore;
  readonly megabytes: number;
  readonly waiting: ((release: Release) => void)[];
  ownHeld: boolean;
  asking: AbortController | undefined;
};

type Acquired =
  | { readonly kind: 'granted'; readonly release: Release }
  | { readonly kind: 'refused'; readonly error: unknown };

async function acquireFor(fan: Fan, ask: AbortController): Promise<Acquired> {
  try {
    return { kind: 'granted', release: await fan.ledger.acquire(fan.megabytes, ask.signal) };
  } catch (error) {
    return { kind: 'refused', error };
  }
}

function handOut(fan: Fan, release: Release): void {
  const next = fan.waiting.shift();
  if (next === undefined) {
    release();
    return;
  }
  next(release);
}

function settle(fan: Fan, ask: AbortController, acquired: Acquired): boolean {
  if (fan.asking !== ask) {
    if (acquired.kind === 'granted') {
      acquired.release();
    }
    return false;
  }
  fan.asking = undefined;
  if (acquired.kind === 'granted') {
    handOut(fan, acquired.release);
  }
  return true;
}

async function askLedger(fan: Fan): Promise<void> {
  const rounds = [0];
  for (const round of rounds) {
    if (fan.asking !== undefined || fan.waiting.length === 0) {
      return;
    }
    const ask = new AbortController();
    fan.asking = ask;
    if (!settle(fan, ask, await acquireFor(fan, ask))) {
      return;
    }
    rounds.push(round + 1);
  }
}

async function askOrReject(fan: Fan, reject: (reason: unknown) => void): Promise<void> {
  try {
    await askLedger(fan);
  } catch (error) {
    reject(error);
  }
}

function withdrawAsk(fan: Fan): void {
  if (fan.waiting.length === 0) {
    fan.asking?.abort();
    fan.asking = undefined;
  }
}

function releaseOwn(fan: Fan): void {
  const next = fan.waiting.shift();
  if (next === undefined) {
    fan.ownHeld = false;
    return;
  }
  withdrawAsk(fan);
  next(() => {
    releaseOwn(fan);
  });
}

function turn(fan: Fan): Promise<Release> {
  if (!fan.ownHeld) {
    fan.ownHeld = true;
    return Promise.resolve(() => {
      releaseOwn(fan);
    });
  }
  return new Promise((resolve, reject) => {
    fan.waiting.push(resolve);
    void askOrReject(fan, reject);
  });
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
  const fan: Fan = { ledger: leases, megabytes, waiting: [], ownHeld: false, asking: undefined };
  return (work) => inTurn(turn(fan), work);
}

/** The fan-out of a step started by the analyzer scheduler, leasing from the ledger it serves. */
export function stepFanOut(environment: Environment, megabytes: number): FanOut {
  return leasedFanOut(sharedMemoryOf(environment), megabytes);
}
