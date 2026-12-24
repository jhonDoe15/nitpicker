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

/**
 * Grants `weight` only when it is free right now, ahead of the requests that wait; `undefined` when it is
 * not. The ledger calls `onRevoke` when a waiting request needs the lease back; the holder then releases it.
 */
export type ImmediateLease = {
  readonly tryAcquire: (weight: number, onRevoke: () => void) => Promise<Release | undefined>;
};

/**
 * Grants `weight` only when it is free right now; `undefined` when it is not, or when no ledger answers. The
 * holder keeps it until its work ends, as a running task does, so nothing asks for it back.
 */
export type KeptLease = {
  readonly tryAcquireKept: (weight: number) => Promise<Release | undefined>;
};

/** A lease that lasts as long as the process that takes it, so a ledger never counts on getting it back. */
export type LastingLease = {
  readonly acquireLasting: (weight: number, signal?: AbortSignal) => Promise<Release>;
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
  readonly waiting: Map<number, (refused: boolean, id: number) => void>;
  readonly revocations: Map<number, () => void>;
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
  const granted = [...connection.waiting.entries()];
  connection.waiting.clear();
  for (const [id, resolve] of granted) {
    resolve(false, id);
  }
  connection.socket?.destroy();
}

function onGranted(connection: Connection, line: string): void {
  const answer = parseJson(line);
  const id = fieldOf(answer, 'id');
  if (typeof id === 'number' && fieldOf(answer, 'revoke') === true) {
    connection.revocations.get(id)?.();
    return;
  }
  const resolve = typeof id === 'number' ? connection.waiting.get(id) : undefined;
  if (typeof id !== 'number' || resolve === undefined) {
    return;
  }
  connection.waiting.delete(id);
  settleWaiting(connection);
  resolve(fieldOf(answer, 'refused') === true, id);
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
    connection.revocations.delete(id);
    connection.socket?.write(`${JSON.stringify({ id, release: true })}\n`);
  };
}

function withdraw(connection: Connection, id: number): void {
  connection.waiting.delete(id);
  settleWaiting(connection);
  connection.socket?.write(`${JSON.stringify({ id, release: true })}\n`);
}

function ask(
  connection: Connection,
  message: Readonly<Record<string, unknown>>,
  onAnswer: (refused: boolean, id: number) => void,
): number {
  const id = connection.nextId;
  connection.nextId += 1;
  connection.waiting.set(id, onAnswer);
  settleWaiting(connection);
  connection.socket?.write(`${JSON.stringify({ id, ...message })}\n`);
  return id;
}

function requested(connection: Connection, weight: number, signal?: AbortSignal): Promise<Release> {
  return new Promise((resolve, reject) => {
    const asked = { id: 0 };
    function onAbort(): void {
      withdraw(connection, asked.id);
      reject(withdrawn());
    }
    signal?.addEventListener('abort', onAbort, { once: true });
    asked.id = ask(connection, { acquire: weight }, (_refused, id) => {
      signal?.removeEventListener('abort', onAbort);
      resolve(connection.lost ? unlimited : releaseOnce(connection, id));
    });
  });
}

function nowGrant(
  connection: Connection,
  { refused, id }: { readonly refused: boolean; readonly id: number },
  onRevoke: () => void,
): Release | undefined {
  if (refused) {
    return undefined;
  }
  if (connection.lost) {
    return unlimited;
  }
  connection.revocations.set(id, onRevoke);
  return releaseOnce(connection, id);
}

function requestedNow(
  connection: Connection,
  weight: number,
  onRevoke: () => void,
): Promise<Release | undefined> {
  return new Promise((resolve) => {
    ask(connection, { acquire: weight, now: true }, (refused, id) => {
      resolve(nowGrant(connection, { refused, id }, onRevoke));
    });
  });
}

function requestedKept(connection: Connection, weight: number): Promise<Release | undefined> {
  return new Promise((resolve) => {
    ask(connection, { acquire: weight, now: true, kept: true }, (refused, id) => {
      resolve(refused || connection.lost ? undefined : releaseOnce(connection, id));
    });
  });
}

export type BrokerSemaphore = Semaphore & ImmediateLease & KeptLease;

export function brokerSemaphore(address: string, open: Connect = connect): BrokerSemaphore {
  const connection: Connection = {
    socket: undefined,
    lost: false,
    nextId: 1,
    waiting: new Map(),
    revocations: new Map(),
  };
  return {
    tryAcquireKept(weight: number): Promise<Release | undefined> {
      if (connection.lost) {
        return Promise.resolve(undefined);
      }
      connection.socket ??= opened(connection, open(address));
      return requestedKept(connection, weight);
    },
    tryAcquire(weight: number, onRevoke: () => void): Promise<Release | undefined> {
      if (weight === 0 || connection.lost) {
        return Promise.resolve(unlimited);
      }
      connection.socket ??= opened(connection, open(address));
      return requestedNow(connection, weight, onRevoke);
    },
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

export function sharedMemoryOf(environment: Environment): BrokerSemaphore | undefined {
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
