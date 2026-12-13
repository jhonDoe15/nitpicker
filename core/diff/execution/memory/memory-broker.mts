import { type Socket, createServer } from 'node:net';
import { type Release, type Semaphore, createWeightedSemaphore } from '../capacity.mts';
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
  readonly resident?: Semaphore;
};

type Lease = {
  cancelled: boolean;
  release: Release | undefined;
  readonly withdraw: AbortController;
  granting?: Promise<void>;
};

/** `resident` counts the memory held, or asked for, by processes that stay for the whole run. */
export type Ledger = {
  readonly semaphore: Semaphore;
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

async function admit(
  { socket, id, lease }: Request,
  ledger: Ledger,
  weight: number,
): Promise<void> {
  let release: Release;
  try {
    release = await ledger.semaphore.acquire(
      Math.min(weight, admissible(ledger)),
      lease.withdraw.signal,
    );
  } catch (error) {
    if (lease.withdraw.signal.aborted) {
      return;
    }
    throw error;
  }
  if (lease.cancelled || socket.destroyed) {
    release();
    return;
  }
  lease.release = release;
  socket.write(`${JSON.stringify({ id })}\n`);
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
      lease.granting = admit({ socket, id, lease }, ledger, Math.max(0, Math.floor(megabytes)));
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

/**
 * Leases of a process that stays for the whole run. While one is held or asked for, every other
 * request is capped at the rest of the ledger: a request for the whole ledger would otherwise
 * wait for memory that is never given back.
 */
function residentSemaphore(ledger: Ledger, resident: { megabytes: number }): Semaphore {
  return {
    async acquire(weight: number, signal?: AbortSignal): Promise<Release> {
      resident.megabytes += weight;
      let held = true;
      const giveBack = (): void => {
        if (held) {
          held = false;
          resident.megabytes -= weight;
        }
      };
      try {
        const release = await ledger.semaphore.acquire(weight, signal);
        return () => {
          giveBack();
          release();
        };
      } catch (error) {
        giveBack();
        throw error;
      }
    },
  };
}

export async function startMemoryBroker(capacityMegabytes: number): Promise<MemoryBroker> {
  const resident = { megabytes: 0 };
  const ledger: Ledger = {
    semaphore: createWeightedSemaphore(capacityMegabytes),
    capacity: capacityMegabytes,
    resident,
  };
  const broker = await serveLedger(ledger);
  return broker.failure === undefined
    ? { ...broker, resident: residentSemaphore(ledger, resident) }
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
