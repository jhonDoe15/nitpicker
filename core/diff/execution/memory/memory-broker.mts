import { type Socket, createServer } from 'node:net';
import {
  type ImmediateLease,
  type KeptLease,
  type LastingLease,
  type Release,
  type Semaphore,
  createWeightedSemaphore,
} from '../capacity.mts';
import { fieldOf, parseJson } from '../../../../shared/values/readers.mts';
import { messageLines } from '../../../../shared/processes/memory/message-lines.mts';
import { MEMORY_BROKER_VARIABLE } from '../../../../shared/processes/memory/memory-lease.mts';
import {
  boundSocket,
  closeServer,
  removeSocketFolder,
} from '../../../../shared/processes/sockets/local-socket.mts';

export { MEMORY_BROKER_VARIABLE };

export type MemoryBroker = {
  readonly environment: Readonly<Record<string, string>>;
  readonly close: () => Promise<void>;
  readonly failure?: string;
  readonly idle?: ImmediateLease;
  readonly resident?: Semaphore & LastingLease;
};

type Lease = {
  cancelled: boolean;
  release: Release | undefined;
  readonly withdraw: AbortController;
  granting?: Promise<Admission>;
};

/** `resident` counts the memory held, or asked for, by processes that stay for the whole run. */
export type Ledger = {
  readonly semaphore: Semaphore & Partial<ImmediateLease & KeptLease>;
  readonly capacity: number;
  readonly resident?: { megabytes: number };
};

function admissible(ledger: Ledger): number {
  return Math.max(0, ledger.capacity - (ledger.resident?.megabytes ?? 0));
}

export type LeaseSocket = { readonly destroyed: boolean; write(text: string): unknown };

type Request = { readonly socket: LeaseSocket; readonly id: number; readonly lease: Lease };

const NO_BROKER: MemoryBroker = { environment: {}, close: () => Promise.resolve() };

function endLease(lease: Lease | undefined): void {
  if (lease === undefined) {
    return;
  }
  lease.cancelled = true;
  lease.withdraw.abort();
  lease.release?.();
  lease.release = undefined;
}

type Admission = { readonly kind: 'granted' | 'withdrawn' | 'cancelled' };

async function admit(
  { socket, id, lease }: Request,
  ledger: Ledger,
  weight: number,
): Promise<Admission> {
  let release: Release;
  try {
    release = await ledger.semaphore.acquire(
      Math.min(weight, admissible(ledger)),
      lease.withdraw.signal,
    );
  } catch {
    return { kind: 'withdrawn' };
  }
  if (lease.cancelled || socket.destroyed) {
    release();
    return { kind: 'cancelled' };
  }
  lease.release = release;
  socket.write(`${JSON.stringify({ id })}\n`);
  return { kind: 'granted' };
}

type Immediate = { readonly weight: number; readonly kept: boolean };

async function acquireNow(
  ledger: Ledger,
  { weight, kept }: Immediate,
  revoke: () => void,
): Promise<Release | undefined> {
  if (weight > admissible(ledger)) {
    return undefined;
  }
  return kept
    ? await ledger.semaphore.tryAcquireKept?.(weight)
    : await ledger.semaphore.tryAcquire?.(weight, revoke);
}

async function admitNow(
  { socket, id, lease }: Request,
  ledger: Ledger,
  asked: Immediate,
): Promise<Admission> {
  const answer = { written: false, revoked: false };
  function revoke(): void {
    answer.revoked = true;
    if (answer.written && !socket.destroyed) {
      socket.write(`${JSON.stringify({ id, revoke: true })}\n`);
    }
  }
  const release = await acquireNow(ledger, asked, revoke);
  if (release !== undefined && (lease.cancelled || socket.destroyed)) {
    release();
    return { kind: 'cancelled' };
  }
  lease.release = release;
  socket.write(`${JSON.stringify(release === undefined ? { id, refused: true } : { id })}\n`);
  answer.written = true;
  if (answer.revoked) {
    revoke();
  }
  return { kind: release === undefined ? 'withdrawn' : 'granted' };
}

export type LeaseRequests = { readonly handle: (line: string) => void; readonly close: () => void };

export function leaseRequests(socket: LeaseSocket, ledger: Ledger): LeaseRequests {
  const leases = new Map<number, Lease>();
  function handle(message: unknown): void {
    const id = fieldOf(message, 'id');
    const megabytes = fieldOf(message, 'acquire');
    if (typeof id !== 'number') {
      return;
    }
    if (typeof megabytes === 'number') {
      const lease: Lease = {
        cancelled: false,
        release: undefined,
        withdraw: new AbortController(),
      };
      leases.set(id, lease);
      const weight = Math.max(0, Math.floor(megabytes));
      const request = { socket, id, lease };
      lease.granting =
        fieldOf(message, 'now') === true
          ? admitNow(request, ledger, { weight, kept: fieldOf(message, 'kept') === true })
          : admit(request, ledger, weight);
      void lease.granting.then(({ kind }) => {
        if (kind === 'withdrawn') {
          leases.delete(id);
        }
      });
      return;
    }
    endLease(leases.get(id));
    leases.delete(id);
  }
  return {
    handle: (line) => {
      handle(parseJson(line));
    },
    close: () => {
      for (const lease of leases.values()) {
        endLease(lease);
      }
      leases.clear();
    },
  };
}

function serve(socket: Socket, ledger: Ledger): void {
  const requests = leaseRequests(socket, ledger);
  socket.setEncoding('utf8');
  socket.on('data', messageLines(requests.handle));
  socket.on('error', () => undefined);
  socket.on('close', requests.close);
}

function residentSemaphore(
  ledger: Semaphore & LastingLease,
  resident: { megabytes: number },
): Semaphore & LastingLease {
  function counted(acquire: Semaphore['acquire']): Semaphore['acquire'] {
    return async (weight, signal) => {
      resident.megabytes += weight;
      let held = true;
      function giveBack(): void {
        if (held) {
          held = false;
          resident.megabytes -= weight;
        }
      }
      try {
        const release = await acquire(weight, signal);
        return () => {
          giveBack();
          release();
        };
      } catch (error) {
        giveBack();
        throw error;
      }
    };
  }
  return { acquire: counted(ledger.acquire), acquireLasting: counted(ledger.acquireLasting) };
}

export async function startMemoryBroker(capacityMegabytes: number): Promise<MemoryBroker> {
  const resident = { megabytes: 0 };
  const weighted = createWeightedSemaphore(capacityMegabytes);
  const ledger: Ledger = {
    semaphore: weighted,
    capacity: capacityMegabytes,
    resident,
  };
  const broker = await serveLedger(ledger);
  return broker.failure === undefined
    ? {
        ...broker,
        resident: residentSemaphore(weighted, resident),
        idle: {
          tryAcquire: (weight, revoke) =>
            acquireNow(ledger, { weight, kept: false }, () => queueMicrotask(revoke)),
        },
      }
    : broker;
}

/** Serves leases of `ledger` to other processes, which find it through `environment`. */
export async function serveLedger(ledger: Ledger): Promise<MemoryBroker> {
  const sockets = new Set<Socket>();
  const server = createServer((socket) => {
    sockets.add(socket);
    socket.on('close', () => sockets.delete(socket));
    serve(socket, ledger);
  });
  const chosen = await boundSocket(server, { pipe: 'memory', folder: 'mb' });
  if ('failed' in chosen) {
    return { ...NO_BROKER, failure: chosen.failed };
  }
  server.unref();
  return {
    environment: { [MEMORY_BROKER_VARIABLE]: chosen.address },
    close: async () => {
      await closeServer(server, sockets);
      await removeSocketFolder(chosen.folder);
    },
  };
}
