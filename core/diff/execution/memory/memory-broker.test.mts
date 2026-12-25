import { EventEmitter } from 'node:events';
import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  type Ledger,
  type LeaseSocket,
  type MemoryBroker,
  MEMORY_BROKER_VARIABLE,
  leaseRequests,
  serveLedger,
  startMemoryBroker,
} from './memory-broker.mts';
import {
  type BrokerSemaphore,
  type BrokerSocket,
  brokerSemaphore,
  sharedMemoryOf,
} from '../../../../shared/processes/memory/memory-lease.mts';
import { chainedSemaphore, createWeightedSemaphore } from '../capacity.mts';
import { runTaskGraph } from '../graph/task-graph.mts';
import { task } from '../test-support/analyzer-task.mts';
import type { AnalyzerTask } from '../tasks.mts';
import { earlierRequestsHandled } from './test-support/handled.mts';

const brokers: MemoryBroker[] = [];

async function broker(capacity: number): Promise<string> {
  const started = await startMemoryBroker(capacity);
  brokers.push(started);
  return started.environment[MEMORY_BROKER_VARIABLE] ?? '';
}

afterEach(async () => {
  vi.unstubAllEnvs();
  vi.restoreAllMocks();
  const closed = await Promise.allSettled(brokers.splice(0).map((started) => started.close()));
  const failure = closed.find((result) => result.status === 'rejected');
  if (failure !== undefined) {
    throw new Error('A memory broker did not close', { cause: failure.reason });
  }
});

async function markWhenGranted(
  request: Promise<unknown>,
  state: { granted: boolean },
): Promise<void> {
  await request;
  state.granted = true;
}

describe('memory broker', () => {
  it('admits leases from several clients against one budget', async () => {
    const address = await broker(1000);
    const first = brokerSemaphore(address);
    const second = brokerSemaphore(address);
    const granted: string[] = [];

    const releaseFirst = await first.acquire(700);
    async function acquireSecond(): Promise<void> {
      await second.acquire(600);
      granted.push('second');
    }
    const secondGranted = acquireSecond();
    await earlierRequestsHandled(second);
    expect(granted).toEqual([]);

    releaseFirst();
    await secondGranted;
    expect(granted).toEqual(['second']);
  });

  it('frees the leases of a client whose connection closes', async () => {
    const started = await startMemoryBroker(1000);
    brokers.push(started);
    const address = started.environment[MEMORY_BROKER_VARIABLE] ?? '';
    const lost = brokerSemaphore(address);
    await lost.acquire(1000);
    await started.close();
    brokers.pop();

    const restarted = await broker(1000);
    expect(await brokerSemaphore(restarted).acquire(1000)).toBeTypeOf('function');
    expect(await lost.acquire(500)).toBeTypeOf('function');
  });

  it('grants right away when no broker answers', async () => {
    const missing = brokerSemaphore('/nonexistent/nitpicker-memory.sock');

    expect(await missing.acquire(500)).toBeTypeOf('function');
    expect(sharedMemoryOf({})).toBeUndefined();
  });

  it('keeps two project schedulers within one machine budget', async () => {
    const address = await broker(10_000);
    const running = new Set<string>();
    const clients = [brokerSemaphore(address), brokerSemaphore(address)];
    const allAsked = Promise.withResolvers<undefined>();
    let asked = 0;
    let most = 0;
    function counted(client: BrokerSemaphore): BrokerSemaphore {
      return {
        ...client,
        acquire: (weight, signal) => {
          const request = client.acquire(weight, signal);
          asked += 1;
          if (asked === 4) {
            allAsked.resolve(undefined);
          }
          return request;
        },
      };
    }
    function project(prefix: string, client: BrokerSemaphore): Promise<unknown> {
      const tasks = ['typecheck', 'structure'].map((name) => ({
        ...task(`${prefix}-${name}`),
        memoryMegabytes: 4000,
      }));
      return runTaskGraph(tasks, {
        maxParallel: 4,
        memoryMegabytes: 10_000,
        sharedMemory: counted(client),
        execute: async ({ name }: AnalyzerTask) => {
          running.add(name);
          most = Math.max(most, running.size);
          await allAsked.promise;
          await Promise.all(clients.map(earlierRequestsHandled));
          running.delete(name);
          return { findings: [] };
        },
      });
    }

    await Promise.all(clients.map((client, index) => project(`project-${String(index)}`, client)));

    expect(most).toBe(2);
  });

  it("makes a task's own processes wait for the memory other tasks hold", async () => {
    const memory = ledger(1000);
    const served = await serveLedger(memory);
    brokers.push(served);
    const order: string[] = [];
    const structureRuns = Promise.withResolvers<undefined>();
    const lintAsked = Promise.withResolvers<undefined>();
    async function leaseForLint(client: BrokerSemaphore): Promise<void> {
      const release = await client.acquire(600);
      order.push('lint leased');
      release();
    }
    const tasks = [
      { ...task('lint'), memoryMegabytes: 400 },
      { ...task('structure'), memoryMegabytes: 400 },
    ];

    await runTaskGraph(tasks, {
      maxParallel: 4,
      memory,
      memoryLeases: served.environment[MEMORY_BROKER_VARIABLE],
      execute: async ({ name, memoryLeases }: AnalyzerTask) => {
        if (name === 'lint' && memoryLeases !== undefined) {
          await structureRuns.promise;
          const client = brokerSemaphore(memoryLeases);
          const leased = leaseForLint(client);
          await earlierRequestsHandled(client);
          lintAsked.resolve(undefined);
          await leased;
        } else {
          structureRuns.resolve(undefined);
          await lintAsked.promise;
          order.push(`${name} done`);
        }
        return { findings: [] };
      },
    });

    expect(order).toEqual(['structure done', 'lint leased']);
  });

  it('reports a failure when no socket folder can be made', async () => {
    vi.stubEnv('TMPDIR', '/nonexistent/nitpicker-tmp');

    const started = await startMemoryBroker(1000);

    expect(started.environment).toEqual({});
    expect(started.failure).toMatch(
      /^Error: ENOENT: no such file or directory, mkdtemp '\/nonexistent\/nitpicker-tmp\/nitpicker-mb-\w+'$/u,
    );
    await expect(started.close()).resolves.toBeUndefined();
  });

  it('reports a failure when the named pipe cannot listen', async () => {
    vi.spyOn(process, 'platform', 'get').mockReturnValue('win32');

    const started = await startMemoryBroker(1000);

    expect(started.environment).toEqual({});
    expect(started.failure).toMatch(
      /^Error: listen E[A-Z]+: [a-z ]+ \\\\\?\\pipe\/nitpicker-memory-\d+-\d+$/u,
    );
  });

  it('rejects a second close of the same broker', async () => {
    const started = await startMemoryBroker(1000);
    await started.close();

    await expect(started.close()).rejects.toThrow(/not running/u);
  });

  it('ignores messages without an id and releases of unknown leases', async () => {
    const socket = fakeLeaseSocket();
    const requests = leaseRequests(socket, ledger(1000));

    requests.handle('{"acquire":10}');
    requests.handle('{"id":7,"release":true}');
    requests.handle('{"id":8,"acquire":1000}');

    await vi.waitFor(() => {
      expect(socket.sent).toEqual(['{"id":8}\n']);
    });
    requests.close();
  });

  it('drops a lease that is released before the broker grants it', async () => {
    const budget = ledger(1000);
    const releaseHolder = await budget.semaphore.acquire(1000);
    const socket = fakeLeaseSocket();
    const requests = leaseRequests(socket, budget);
    requests.handle('{"id":1,"acquire":500}');
    requests.handle('{"id":1,"release":true}');

    releaseHolder();
    expect(await budget.semaphore.acquire(1000)).toBeTypeOf('function');
    expect(socket.sent).toEqual([]);
  });

  it('lets the requests behind a withdrawn request take its place', async () => {
    const budget = ledger(1000);
    const releaseHolder = await budget.semaphore.acquire(600);
    const socket = fakeLeaseSocket();
    const requests = leaseRequests(socket, budget);
    requests.handle('{"id":1,"acquire":800}');
    requests.handle('{"id":2,"acquire":300}');
    requests.handle('{"id":3,"acquire":1001,"now":true}');
    await vi.waitFor(() => {
      expect(socket.sent).toEqual(['{"id":3,"refused":true}\n']);
    });

    requests.handle('{"id":1,"release":true}');
    await vi.waitFor(() => {
      expect(socket.sent).toEqual(['{"id":3,"refused":true}\n', '{"id":2}\n']);
    });

    releaseHolder();
    requests.close();
    expect(await budget.semaphore.acquire(1000)).toBeTypeOf('function');
  });

  it('frees the grant of a client that left while it waited', async () => {
    const budget = ledger(1000);
    const releaseHolder = await budget.semaphore.acquire(1000);
    const socket = fakeLeaseSocket();
    leaseRequests(socket, budget).handle('{"id":1,"acquire":500}');
    socket.destroyed = true;

    releaseHolder();
    expect(await budget.semaphore.acquire(1000)).toBeTypeOf('function');
    expect(socket.sent).toEqual([]);
  });
});

describe('broker semaphore', () => {
  it('reads the broker address from the environment', () => {
    expect(sharedMemoryOf({ [MEMORY_BROKER_VARIABLE]: '' })).toBeUndefined();
    expect(sharedMemoryOf({ [MEMORY_BROKER_VARIABLE]: '/tmp/broker.sock' })).toHaveProperty(
      'acquire',
    );
  });

  it('skips grants for unknown ids and releases a lease only once', async () => {
    const socket = new FakeBrokerSocket();
    const acquired = brokerSemaphore('/broker', () => socket).acquire(10);
    socket.emit('data', '{"id":99}\n{"other":1}\n{"id":1}\n');
    const release = await acquired;

    release();
    release();

    expect(socket.sent).toEqual([
      'encoding',
      'ref',
      '{"id":1,"acquire":10}\n',
      'unref',
      '{"id":1,"release":true}\n',
    ]);
  });

  it('grants an immediate lease at once when the connection is lost before the answer', async () => {
    const socket = new FakeBrokerSocket();
    const asked = brokerSemaphore('/broker', () => socket).tryAcquire(10, () => undefined);
    socket.emit('close');
    const release = await asked;

    release?.();

    expect(release).toBeTypeOf('function');
    expect(socket.sent).toEqual(['encoding', 'ref', '{"id":1,"acquire":10,"now":true}\n']);
  });
});

describe('resident leases', () => {
  async function residentBroker(capacity: number): Promise<MemoryBroker> {
    const started = await startMemoryBroker(capacity);
    brokers.push(started);
    return started;
  }

  it('admits a request for the whole ledger while a resident lease holds part of it', async () => {
    const started = await residentBroker(1000);
    const releaseResident = await started.resident?.acquire(300);
    const client = brokerSemaphore(started.environment[MEMORY_BROKER_VARIABLE] ?? '');

    const releaseWhole = await client.acquire(1000);
    const later = client.acquire(1);
    const state = { granted: false };
    void markWhenGranted(later, state);
    await earlierRequestsHandled(client);
    expect(state.granted).toBe(false);

    releaseWhole();
    (await later)();
    releaseResident?.();
  });

  it('gives the whole ledger back once the resident lease ends or is withdrawn', async () => {
    const started = await residentBroker(1000);
    const resident = started.resident;
    const client = brokerSemaphore(started.environment[MEMORY_BROKER_VARIABLE] ?? '');
    const releaseHolder = await client.acquire(1000);
    const withdraw = new AbortController();
    const pending = resident?.acquire(300, withdraw.signal);
    withdraw.abort();
    await expect(pending).rejects.toThrow('withdrawn');
    releaseHolder();

    const releaseResident = await resident?.acquire(300);
    releaseResident?.();
    const releaseAll = await client.acquire(1000);
    const blocked = client.acquire(1);
    const state = { granted: false };
    void markWhenGranted(blocked, state);
    await earlierRequestsHandled(client);
    expect(state.granted).toBe(false);
    releaseAll();
    (await blocked)();
  });
});

describe('withdrawn broker requests', () => {
  it('withdraws a waiting request so it no longer holds the process open', async () => {
    const socket = new FakeBrokerSocket();
    const withdraw = new AbortController();
    const acquired = brokerSemaphore('/broker', () => socket).acquire(10, withdraw.signal);

    withdraw.abort();
    socket.emit('data', '{"id":1}\n');

    await expect(acquired).rejects.toThrow('withdrawn');
    expect(socket.sent).toEqual([
      'encoding',
      'ref',
      '{"id":1,"acquire":10}\n',
      'unref',
      '{"id":1,"release":true}\n',
    ]);
  });

  it('grants a request of no weight at once and gives a resident lease back only once', async () => {
    const started = await startMemoryBroker(1000);
    brokers.push(started);
    const none = await createWeightedSemaphore(10).acquire(0);
    const resident = await started.resident?.acquire(300);

    expect(() => {
      none();
      resident?.();
      resident?.();
    }).not.toThrow();
  });

  it('refuses a local request whose signal is already aborted', async () => {
    const withdraw = new AbortController();
    withdraw.abort();

    await expect(createWeightedSemaphore(10).acquire(1, withdraw.signal)).rejects.toThrow(
      'withdrawn',
    );
  });

  it('refuses a request whose signal is already aborted', async () => {
    const opened = vi.fn(() => new FakeBrokerSocket());
    const withdraw = new AbortController();
    withdraw.abort();

    await expect(brokerSemaphore('/broker', opened).acquire(10, withdraw.signal)).rejects.toThrow(
      'withdrawn',
    );
    expect(opened).not.toHaveBeenCalled();
  });

  it('keeps a granted lease when its signal aborts later', async () => {
    const socket = new FakeBrokerSocket();
    const withdraw = new AbortController();
    const acquired = brokerSemaphore('/broker', () => socket).acquire(10, withdraw.signal);
    socket.emit('data', '{"id":1}\n');
    const release = await acquired;

    withdraw.abort();
    release();

    expect(socket.sent.filter((line) => line.includes('release'))).toEqual([
      '{"id":1,"release":true}\n',
    ]);
  });

  it('passes a withdrawal through both ledgers of a chain', async () => {
    const first = createWeightedSemaphore(1000);
    const second = createWeightedSemaphore(1000);
    const releaseSecond = await second.acquire(1000);
    const withdraw = new AbortController();
    const askedSecond = vi.fn(second.acquire);
    const chain = chainedSemaphore(first, { acquire: askedSecond });
    const acquired = chain.acquire(500, withdraw.signal);
    await vi.waitFor(() => {
      expect(askedSecond).toHaveBeenCalledOnce();
    });

    withdraw.abort();

    await expect(acquired).rejects.toThrow('withdrawn');
    expect(await first.acquire(1000)).toBeTypeOf('function');
    releaseSecond();
  });
});

function ledger(capacity: number): Ledger {
  return { semaphore: createWeightedSemaphore(capacity), capacity };
}

function fakeLeaseSocket(): LeaseSocket & { sent: string[]; destroyed: boolean } {
  const sent: string[] = [];
  return {
    sent,
    destroyed: false,
    write: (text: string) => {
      sent.push(text);
      return true;
    },
  };
}

class FakeBrokerSocket extends EventEmitter implements BrokerSocket {
  readonly sent: string[] = [];
  private closed = false;

  setEncoding(): void {
    this.sent.push('encoding');
  }

  ref(): void {
    this.sent.push('ref');
  }

  unref(): void {
    this.sent.push('unref');
  }

  write(text: string): boolean {
    this.sent.push(text);
    return true;
  }

  destroy(): void {
    if (!this.closed) {
      this.closed = true;
      this.emit('close');
    }
  }
}
