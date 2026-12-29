import type { ImmediateLease, Release } from '../../../../shared/processes/memory/memory-lease.mts';

export type IdleHost = {
  readonly key: string;
  readonly pool?: Keeping | undefined;
  readonly doneWork: ReadonlySet<string>;
  readonly idleExitMs: number;
  readonly residentMegabytes: () => number;
  readonly referenced: (referenced: boolean) => void;
  readonly end: () => void;
};

/**
 * How a process that runs one job after another (a project worker) keeps its idle hosts: at most `maxIdle`,
 * none past `lingerMs` without a job, each holding a lease of its resident size from `memory`, granted at once
 * or the host ends.
 */
export type Keeping = {
  readonly maxIdle: number;
  readonly lingerMs: number;
  readonly memory: ImmediateLease | undefined;
};

type Entry = {
  readonly host: IdleHost;
  timer: NodeJS.Timeout | undefined;
  release: Release | undefined;
};

const ANSWER_WAIT_MS = 1_000;

const shelf: Entry[] = [];
const state: { keeping: Keeping | undefined; inJob: boolean } = {
  keeping: undefined,
  inJob: false,
};

function stopTimer(entry: Entry): void {
  clearTimeout(entry.timer);
  entry.timer = undefined;
}

function unshelve(entry: Entry): void {
  const index = shelf.indexOf(entry);
  if (index >= 0) {
    shelf.splice(index, 1);
  }
  stopTimer(entry);
  entry.release?.();
  entry.release = undefined;
}

function discard(entry: Entry): void {
  unshelve(entry);
  entry.host.end();
}

function expireAfter(entry: Entry, delayMs: number): void {
  stopTimer(entry);
  entry.timer = setTimeout(() => {
    discard(entry);
  }, delayMs);
  entry.timer.unref();
}

function startExpiry(entry: Entry): void {
  const keeping = entry.host.pool ?? state.keeping;
  if (keeping === undefined) {
    expireAfter(entry, entry.host.idleExitMs);
  } else if (entry.host.pool !== undefined || !state.inJob) {
    expireAfter(entry, Math.max(keeping.lingerMs, entry.host.idleExitMs));
  }
}

function stillUnleased(entry: Entry): boolean {
  return shelf.includes(entry) && entry.release === undefined;
}

function endIfShelved(entry: Entry): void {
  if (shelf.includes(entry)) {
    discard(entry);
  }
}

type Leasing = { readonly kind: 'held' | 'not held' };

async function leaseResident(entry: Entry, memory: ImmediateLease): Promise<Leasing> {
  try {
    await holdResident(entry, memory);
    return { kind: 'held' };
  } catch {
    endIfShelved(entry);
    return { kind: 'not held' };
  }
}

async function holdResident(entry: Entry, memory: ImmediateLease): Promise<void> {
  const unanswered = setTimeout(() => {
    if (stillUnleased(entry)) {
      discard(entry);
    }
  }, ANSWER_WAIT_MS);
  unanswered.unref();
  const release = await memory.tryAcquire(entry.host.residentMegabytes(), () => {
    endIfShelved(entry);
  });
  clearTimeout(unanswered);
  if (release === undefined) {
    if (stillUnleased(entry)) {
      discard(entry);
    }
  } else if (stillUnleased(entry)) {
    entry.release = release;
  } else {
    release();
  }
}

function inPool(pool: Keeping | undefined): Entry[] {
  return shelf.filter(({ host }) => host.pool === pool);
}

function makeRoom(maxIdle: number, pool?: Keeping): void {
  const entries = inPool(pool);
  for (const oldest of entries.slice(0, Math.max(0, entries.length - maxIdle + 1))) {
    discard(oldest);
  }
}

export function shelveHost(host: IdleHost): void {
  const keeping = host.pool ?? state.keeping;
  if (keeping !== undefined) {
    makeRoom(keeping.maxIdle, host.pool);
  }
  if (keeping !== undefined && keeping.maxIdle < 1) {
    host.end();
    return;
  }
  host.referenced(false);
  const entry: Entry = { host, timer: undefined, release: undefined };
  shelf.push(entry);
  startExpiry(entry);
  if (keeping?.memory !== undefined) {
    void leaseResident(entry, keeping.memory);
  }
}

/**
 * Takes an idle host with `key`, if any: the one that went idle first among those that have done `work`,
 * or among all when none has.
 */
export function takeIdleHost(key: string, work: string, pool?: Keeping): IdleHost | undefined {
  const fitting = shelf.filter(({ host }) => host.pool === pool && host.key === key);
  const entry = fitting.find(({ host }) => host.doneWork.has(work)) ?? fitting[0];
  if (entry === undefined) {
    return undefined;
  }
  unshelve(entry);
  entry.host.referenced(true);
  return entry.host;
}

export function forgetIdleHost(host: IdleHost): void {
  const entry = shelf.find((candidate) => candidate.host === host);
  if (entry !== undefined) {
    unshelve(entry);
  }
}

export function idleHostCount(): number {
  return shelf.length;
}

export function endIdleHosts(pool?: Keeping): void {
  for (const entry of inPool(pool)) {
    discard(entry);
  }
}

/** Keeps idle hosts between jobs as `keeping` says; `undefined` goes back to each host's own idle exit. */
export function keepIdleHosts(keeping: Keeping | undefined): void {
  state.keeping = keeping;
  if (keeping !== undefined) {
    makeRoom(keeping.maxIdle + 1);
  }
}

/** While a job runs its idle hosts wait for it. */
export function startJob(): void {
  state.inJob = true;
  for (const entry of inPool(undefined)) {
    stopTimer(entry);
  }
}

/** After a job its idle hosts stay `lingerMs` for the next one. */
export function endJob(): void {
  state.inJob = false;
  for (const entry of inPool(undefined)) {
    startExpiry(entry);
  }
}
