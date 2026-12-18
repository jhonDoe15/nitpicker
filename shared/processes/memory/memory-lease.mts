import { connect } from 'node:net';
import { fieldOf, parseJson } from '../../values/readers.mts';
import { messageLines } from './message-lines.mts';

export const MEMORY_BROKER_VARIABLE = 'NITPICKER_MEMORY_BROKER';

export type Release = () => void;

/**
 * A memory ledger. Aborting `signal` withdraws a request that is still waiting: its promise
 * rejects, and a lease granted after the abort goes straight back.
 */
export type Semaphore = {
  readonly acquire: (weight: number, signal?: AbortSignal) => Promise<Release>;
};

export function withdrawn(): Error {
  return new Error('The memory lease request was withdrawn');
}

type Environment = Readonly<Record<string, string | undefined>>;

export type BrokerSocket = {
  setEncoding(encoding: BufferEncoding): unknown;
  on(event: string, listener: (chunk: string) => void): unknown;
  ref(): unknown;
  unref(): unknown;
  write(text: string): unknown;
  destroy(): unknown;
};

type Connect = (address: string) => BrokerSocket;

type Connection = {
  socket: BrokerSocket | undefined;
  lost: boolean;
  nextId: number;
  readonly waiting: Map<number, () => void>;
};

function unlimited(): void {
  return undefined;
}

function settleWaiting({ socket, waiting }: Connection): void {
  if (waiting.size > 0) {
    socket?.ref();
  } else {
    socket?.unref();
  }
}

function loseConnection(connection: Connection): void {
  connection.lost = true;
  const granted = [...connection.waiting.values()];
  connection.waiting.clear();
  for (const resolve of granted) {
    resolve();
  }
  connection.socket?.destroy();
}

function onGranted(connection: Connection, line: string): void {
  const id = fieldOf(parseJson(line), 'id');
  const resolve = typeof id === 'number' ? connection.waiting.get(id) : undefined;
  if (typeof id !== 'number' || resolve === undefined) {
    return;
  }
  connection.waiting.delete(id);
  settleWaiting(connection);
  resolve();
}

function opened(connection: Connection, socket: BrokerSocket): BrokerSocket {
  socket.setEncoding('utf8');
  socket.on(
    'data',
    messageLines((line) => {
      onGranted(connection, line);
    }),
  );
  socket.on('error', () => {
    loseConnection(connection);
  });
  socket.on('close', () => {
    loseConnection(connection);
  });
  return socket;
}

function releaseOnce(connection: Connection, id: number): Release {
  let released = false;
  return () => {
    if (released || connection.lost) {
      return;
    }
    released = true;
    connection.socket?.write(`${JSON.stringify({ id, release: true })}\n`);
  };
}

function withdraw(connection: Connection, id: number): boolean {
  if (!connection.waiting.delete(id)) {
    return false;
  }
  settleWaiting(connection);
  if (!connection.lost) {
    connection.socket?.write(`${JSON.stringify({ id, release: true })}\n`);
  }
  return true;
}

function requested(connection: Connection, weight: number, signal?: AbortSignal): Promise<Release> {
  const id = connection.nextId;
  connection.nextId += 1;
  return new Promise((resolve, reject) => {
    function onAbort(): void {
      if (withdraw(connection, id)) {
        reject(withdrawn());
      }
    }
    connection.waiting.set(id, () => {
      signal?.removeEventListener('abort', onAbort);
      resolve(connection.lost ? unlimited : releaseOnce(connection, id));
    });
    signal?.addEventListener('abort', onAbort, { once: true });
    settleWaiting(connection);
    connection.socket?.write(`${JSON.stringify({ id, acquire: weight })}\n`);
  });
}

export function brokerSemaphore(address: string, open: Connect = connect): Semaphore {
  const connection: Connection = { socket: undefined, lost: false, nextId: 1, waiting: new Map() };
  return {
    acquire(weight: number, signal?: AbortSignal): Promise<Release> {
      if (signal?.aborted === true) {
        return Promise.reject(withdrawn());
      }
      if (weight === 0 || connection.lost) {
        return Promise.resolve(unlimited);
      }
      connection.socket ??= opened(connection, open(address));
      return requested(connection, weight, signal);
    },
  };
}

export function sharedMemoryOf(environment: Environment): Semaphore | undefined {
  const address = environment[MEMORY_BROKER_VARIABLE];
  return address === undefined || address === '' ? undefined : brokerSemaphore(address);
}

type Pending = { granted: Release | undefined; failure: unknown };

type Grant = {
  readonly semaphore: Semaphore;
  readonly weight: number;
  readonly withdraw: AbortController;
  readonly pending: Pending;
};

async function grantInto({ semaphore, weight, withdraw, pending }: Grant): Promise<void> {
  try {
    const release = await semaphore.acquire(weight, withdraw.signal);
    if (withdraw.signal.aborted) {
      release();
    } else {
      pending.granted = release;
    }
  } catch (error) {
    pending.failure = error;
  }
}

/**
 * Asks `semaphore` for `weight` without waiting for it: the caller goes on at once, and the
 * returned release gives the lease back once granted, or withdraws the request if it was not.
 */
export function pendingLease(semaphore: Semaphore, weight: number): Release {
  const withdraw = new AbortController();
  const pending: Pending = { granted: undefined, failure: undefined };
  void grantInto({ semaphore, weight, withdraw, pending });
  return () => {
    withdraw.abort();
    pending.granted?.();
    pending.granted = undefined;
  };
}
