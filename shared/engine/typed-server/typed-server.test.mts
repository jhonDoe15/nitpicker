import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { connect } from 'node:net';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { parseJson, textOf } from '../../values/readers.mts';
import {
  admissionMemoryMegabytes,
  sharedCompilerLimitMegabytes,
} from '../../processes/memory/node-heap.mts';
import {
  SERVE,
  TYPED_SERVER_VARIABLE,
  type TypedServer,
  startTypedServer,
} from './typed-server.mts';
import type { Semaphore } from '../../processes/memory/memory-lease.mts';
import { recordingLedger } from './test-support/recording-ledger.mts';
import { type Answer, answerOf, exchange, NO_ANSWER } from './test-support/exchange.mts';
import { FAKE_ENGINE } from './test-support/fake-engine.mts';

const servers: TypedServer[] = [];
const folders: string[] = [];

type Started = {
  readonly limitMs?: number;
  readonly memoryMegabytes?: number;
  readonly memory?: Semaphore;
  readonly environment?: Record<string, string>;
  readonly calls?: number;
  readonly measure?: (pid: number) => number | undefined;
  readonly sampleMs?: number;
};

const ledger = recordingLedger;

async function started({ environment = {}, ...options }: Started = {}): Promise<string> {
  const server = await startTypedServer(environment, {
    binary: process.execPath,
    arguments: ['-e', FAKE_ENGINE],
    ...options,
  });
  servers.push(server);
  const address = server.environment[TYPED_SERVER_VARIABLE];
  if (address === undefined) {
    throw new Error('no typed server');
  }
  return address;
}

function call(address: string, first: string): Promise<Answer> {
  return exchange(address, (socket) => {
    socket.write(`${JSON.stringify({ args: [first] })}\n`);
  });
}

function callInPieces(address: string, padding: number): Promise<Answer> {
  return exchange(address, (socket) => {
    const line = `${JSON.stringify({ args: ['pieces'], padding: 'p'.repeat(padding) })}\n`;
    const half = Math.floor(line.length / 2);
    socket.write(line.slice(0, half), () => socket.write(line.slice(half)));
  });
}

type Pending = {
  readonly weights: number[];
  readonly signals: AbortSignal[];
  readonly grants: (() => void)[];
  readonly released: string[];
};

const ROOM_MEGABYTES = 1280;

function pendingMemory(refuse = false): Semaphore & Pending {
  const pending: Pending = { weights: [], signals: [], grants: [], released: [] };
  return {
    ...pending,
    acquire: (weight, signal) => {
      if (weight !== ROOM_MEGABYTES) {
        return new Promise(() => undefined);
      }
      pending.weights.push(weight);
      if (signal !== undefined) {
        pending.signals.push(signal);
      }
      if (refuse) {
        return Promise.reject(new Error('refused'));
      }
      return new Promise((resolve) => {
        pending.grants.push(() => {
          resolve(() => pending.released.push('release'));
        });
      });
    },
  };
}

function abortable(): Semaphore {
  return {
    acquire: (_weight, signal) =>
      new Promise((_resolve, reject) => {
        signal?.addEventListener('abort', () => {
          reject(new Error('aborted'));
        });
      }),
  };
}

type Arrivals = {
  readonly environment: Record<string, string>;
  readonly reached: (names: readonly string[]) => Promise<void>;
};

function arrivals(): Arrivals {
  const folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-typed-arrivals-'));
  folders.push(folder);
  const file = path.join(folder, 'arrivals');
  return {
    environment: { ARRIVALS: file },
    reached: (names) =>
      vi.waitFor(
        () => {
          const seen = existsSync(file) ? readFileSync(file, 'utf8').trimEnd().split('\n') : [];
          expect(seen.toSorted()).toEqual(names);
        },
        { timeout: 5000, interval: 10 },
      ),
  };
}

function pidOf(answer: Answer): string {
  return answer.stderr.split(' ')[2] ?? '';
}

afterEach(async () => {
  vi.unstubAllEnvs();
  for (const folder of folders.splice(0)) {
    rmSync(folder, { recursive: true, force: true });
  }
  const closed = await Promise.allSettled(servers.splice(0).map((server) => server.close()));
  const failure = closed.find((result) => result.status === 'rejected');
  if (failure !== undefined) {
    throw new Error('A typed server did not close', { cause: failure.reason });
  }
});

describe('typed server', () => {
  it('answers every call on one engine, one call at a time when it may take one', async () => {
    const address = await started({ calls: 1 });
    const answers = await Promise.all(['a', 'b', 'c'].map((name) => call(address, name)));
    expect(answers.map(({ status }) => status)).toEqual([0, 0, 0]);
    expect(answers.map(({ stderr }) => stderr.split(' ')[0])).toEqual(['a', 'b', 'c']);
    expect(answers.some(({ stderr }) => stderr.includes('overlapping'))).toBe(false);
    expect(new Set(answers.map(pidOf)).size).toBe(1);
  });

  it('answers calls at once on one engine, up to the calls it may take', async () => {
    const address = await started({ calls: 2 });
    const answers = await Promise.all(['slow', 'b', 'c'].map((name) => call(address, name)));
    expect(answers.map(({ stderr }) => stderr.split(' ')[0])).toEqual(['slow', 'b', 'c']);
    expect(answers.map(({ stderr }) => stderr.includes('overlapping'))).toEqual([
      false,
      true,
      true,
    ]);
    expect(new Set(answers.map(pidOf)).size).toBe(1);
  });

  it('runs a further call at once only with room leased for its program', async () => {
    const memory = ledger();
    const address = await started({ memoryMegabytes: 2560, memory, calls: 4 });
    const answers = await Promise.all([call(address, 'slow'), call(address, 'b')]);
    expect(answers.map(({ stderr }) => stderr.includes('overlapping'))).toEqual([false, true]);
    expect(memory.events).toEqual(['lease 3072', 'lease 1280', 'release']);
  });

  it('leases its own processes as lasting and the room of a further call as temporary', async () => {
    const memory = ledger();
    const lasting = ledger();
    const marked = { ...memory, acquireLasting: lasting.acquire };
    const address = await started({ memoryMegabytes: 2560, memory: marked, calls: 4 });
    await Promise.all([call(address, 'slow'), call(address, 'b')]);
    expect(lasting.events).toEqual(['lease 3072']);
    expect(memory.events).toEqual(['lease 1280', 'release']);
  });

  it('runs calls one after another while the ledger has no room for another program', async () => {
    const full: Semaphore = { acquire: () => new Promise(() => undefined) };
    const address = await started({ memory: full, calls: 4 });
    const answers = await Promise.all([call(address, 'slow'), call(address, 'b')]);
    expect(answers.map(({ status, stderr }) => [status, stderr.includes('overlapping')])).toEqual([
      [0, false],
      [0, false],
    ]);
  });

  it('withdraws its ask for room once no call waits', async () => {
    const signals: AbortSignal[] = [];
    const full: Semaphore = {
      acquire: (_weight, signal) => {
        if (signal !== undefined) {
          signals.push(signal);
        }
        return new Promise(() => undefined);
      },
    };
    const address = await started({ memory: full, calls: 4 });
    await Promise.all([call(address, 'slow'), call(address, 'b')]);
    expect(signals.map(({ aborted }) => aborted)).toEqual([false, true]);
  });

  it('queues the calls beyond the calls it may take until one ends', async () => {
    const address = await started({ calls: 2 });
    const answers = await Promise.all([
      call(address, 'slow'),
      call(address, 'b'),
      call(address, 'c'),
    ]);
    expect(answers.map(({ status }) => status)).toEqual([0, 0, 0]);
    expect(new Set(answers.map(pidOf)).size).toBe(1);
  });

  it('asks for room once for all waiting calls and again once it is granted', async () => {
    const memory = pendingMemory();
    const address = await started({ memoryMegabytes: 2560, memory, calls: 4 });
    const answers = Promise.all([call(address, 'slow'), call(address, 'b'), call(address, 'c')]);
    await vi.waitFor(() => {
      expect(memory.weights).toHaveLength(1);
    });
    memory.grants.at(0)?.();
    await vi.waitFor(() => {
      expect(memory.weights).toHaveLength(2);
    });
    memory.grants.at(1)?.();
    expect((await answers).map(({ status }) => status)).toEqual([0, 0, 0]);
    expect(memory.released).toEqual(['release', 'release']);
  });

  it('runs a call on its own when its ask for room is refused', async () => {
    const memory = pendingMemory(true);
    const address = await started({ memoryMegabytes: 2560, memory, calls: 4 });
    const answers = await Promise.all([call(address, 'slow'), call(address, 'b')]);
    expect(answers.map(({ status, stderr }) => [status, stderr.includes('overlapping')])).toEqual([
      [0, false],
      [0, false],
    ]);
    expect(memory.weights).toHaveLength(1);
  });

  it('forgets an ask for room that is aborted once nothing waits for it', async () => {
    const address = await started({ memory: abortable(), calls: 4 });
    const answers = await Promise.all([call(address, 'slow'), call(address, 'b')]);
    expect(answers.map(({ status }) => status)).toEqual([0, 0]);
  });

  it('gives back room that is granted after nothing waits for it any more', async () => {
    const memory = pendingMemory();
    const address = await started({ memoryMegabytes: 2560, memory, calls: 4 });
    await Promise.all([call(address, 'slow'), call(address, 'b')]);
    expect(memory.signals.map(({ aborted }) => aborted)).toEqual([true]);
    memory.grants.at(0)?.();
    await vi.waitFor(() => {
      expect(memory.released).toEqual(['release']);
    });
  });

  it('keeps the engine for the other calls when one caller goes away', async () => {
    const { environment, reached } = arrivals();
    const address = await started({ calls: 2, environment });
    const slow = call(address, 'slow');
    const socket = connect(address);
    socket.on('error', () => undefined);
    socket.write(`${JSON.stringify({ args: ['hang'] })}\n`);
    await reached(['hang', 'slow']);
    socket.destroy();
    const answer = await slow;
    expect([answer.status, answer.stderr.includes('overlapping')]).toEqual([0, false]);
  });

  it('refuses a job line that is not a JSON object', async () => {
    const address = await started();
    const answer = await exchange(address, (socket) => {
      socket.write('[1]\n');
    });
    expect(answer).toEqual({ status: 2, stderr: 'a typed job is a JSON object' });
  });

  it('gives the compiler a soft memory limit unless one is set', async () => {
    const limited = await started({ memoryMegabytes: 2560 });
    expect((await call(limited, 'limit')).stderr).toBe('2560MiB');
    const chosen = await started({ memoryMegabytes: 2560, environment: { GOMEMLIMIT: '4GiB' } });
    expect((await call(chosen, 'limit')).stderr).toBe('4GiB');
  });

  it("leases the compiler's limit from the run's ledger while an engine runs", async () => {
    const memory = ledger();
    const address = await started({ memoryMegabytes: 2560, memory, calls: 1 });
    expect(memory.events).toEqual([]);

    await Promise.all([call(address, 'a'), call(address, 'b')]);
    expect(memory.events).toEqual(['lease 3072']);

    expect((await call(address, 'quit')).stderr).toBe('bye');
    await vi.waitFor(() => {
      expect(memory.events).toEqual(['lease 3072', 'release']);
    });
    await call(address, 'c');
    expect(memory.events).toEqual(['lease 3072', 'release', 'lease 3072']);
  });

  it('grows its lease to the measured size of the engine while it runs, and gives it all back', async () => {
    vi.stubEnv('NITPICKER_RUN_MEMORY_MB', String(admissionMemoryMegabytes()));
    const memory = ledger();
    const address = await started({
      memoryMegabytes: 2560,
      memory,
      calls: 1,
      measure: () => 3372,
      sampleMs: 10,
    });

    expect((await call(address, 'slow')).status).toBe(0);
    expect(memory.events).toEqual(['lease 3072', 'lease 512']);
    expect((await call(address, 'quit')).stderr).toBe('bye');
    await vi.waitFor(() => {
      expect(memory.events).toEqual(['lease 3072', 'lease 512', 'release', 'release']);
    });
  });

  it('leases the engine without measuring it when the platform cannot measure', async () => {
    const memory = ledger();
    const platform = Object.getOwnPropertyDescriptor(process, 'platform');
    Object.defineProperty(process, 'platform', { value: 'darwin' });
    try {
      const address = await started({ memoryMegabytes: 2560, memory, calls: 1 });
      expect((await call(address, 'quit')).stderr).toBe('bye');
      await vi.waitFor(() => {
        expect(memory.events).toEqual(['lease 3072', 'release']);
      });
    } finally {
      Object.defineProperty(process, 'platform', platform ?? { value: 'linux' });
    }
  });

  it('answers typed calls while its lease still waits for memory', async () => {
    const waiting: Semaphore = { acquire: () => new Promise(() => undefined) };
    const address = await started({ memory: waiting });
    expect((await call(address, 'a')).status).toBe(0);
  });

  it('sizes the compiler limit from machine memory, 2 GiB at least', () => {
    expect(sharedCompilerLimitMegabytes(15 * 1024 ** 3)).toBe(2560);
    expect(sharedCompilerLimitMegabytes(8 * 1024 ** 3)).toBe(2048);
  });

  it('leaves a call unanswered when the engine stops, so it runs alone, and starts a new engine', async () => {
    const address = await started();
    const before = await call(address, 'a');
    expect(await call(address, 'crash')).toEqual(NO_ANSWER);
    const after = await call(address, 'b');
    expect(after.status).toBe(0);
    expect(pidOf(after)).not.toBe(pidOf(before));
  });

  it('stops the engine of a call whose caller went away', async () => {
    const { environment, reached } = arrivals();
    const memory = ledger();
    const address = await started({ memoryMegabytes: 2560, memory, environment });
    const before = await call(address, 'a');
    const socket = connect(address);
    socket.on('error', () => undefined);
    socket.write(`${JSON.stringify({ args: ['hang'] })}\n`);
    await reached(['a', 'hang']);
    socket.destroy();
    await vi.waitFor(() => {
      expect(memory.events).toEqual(['lease 3072', 'release']);
    });
    const after = await call(address, 'b');
    expect(after.status).toBe(0);
    expect(pidOf(after)).not.toBe(pidOf(before));
  });

  it('closes while a call runs without waiting for it', async () => {
    const { environment, reached } = arrivals();
    const address = await started({ environment });
    const hung = call(address, 'hang');
    await reached(['hang']);
    await servers.splice(0).at(0)?.close();
    expect(await hung).toEqual(NO_ANSWER);
  });

  it('stops a call that takes longer than the limit', async () => {
    const address = await started({ limitMs: 1000 });
    expect(await call(address, 'hang')).toEqual({
      status: 1,
      stderr: 'the typed checks took longer than 1 seconds',
    });
    expect((await call(address, 'b')).status).toBe(0);
  });

  it('leaves a call unanswered when the engine writes something that is not an answer', async () => {
    const address = await started();
    expect(await call(address, 'noise')).toEqual(NO_ANSWER);
    expect((await call(address, 'b')).status).toBe(0);
  });

  it('is not started without an engine or when switched off', async () => {
    const off = await startTypedServer({ [TYPED_SERVER_VARIABLE]: 'off' }, { binary: 'engine' });
    const missing = await startTypedServer({ NITPICKER_ENGINE: 'off' });
    expect(off.environment).toEqual({});
    expect(missing.environment).toEqual({});
  });

  it('answers a call whose line arrives in pieces', async () => {
    const address = await started();
    const answer = new Promise<Answer>((resolve) => {
      const socket = connect(address);
      let text = '';
      socket.setEncoding('utf8');
      socket.on('data', (chunk: string) => {
        text += chunk;
      });
      socket.on('close', () => {
        resolve(answerOf(parseJson(text)));
      });
      socket.write('{"args":');
      setTimeout(() => socket.write('["a"]}\n'), 50);
    });
    expect((await answer).stderr.split(' ')[0]).toBe('a');
  });

  it('reads nothing more from an engine it stopped for a line that is not an answer', async () => {
    const address = await started();
    expect(await call(address, 'noisy')).toEqual(NO_ANSWER);
    expect((await call(address, 'b')).status).toBe(0);
  });

  it('starts a new engine for the next call when the engine exits between calls', async () => {
    const memory = ledger();
    const address = await started({ memoryMegabytes: 2560, memory });
    const before = await call(address, 'quit');
    await vi.waitFor(() => {
      expect(memory.events).toEqual(['lease 3072', 'release']);
    });
    const after = await call(address, 'b');
    expect([before.stderr, after.status]).toEqual(['bye', 0]);
  });

  it.skipIf(process.platform === 'win32')(
    'runs the engine with the typed serve command by default',
    async () => {
      const folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-typed-engine-'));
      folders.push(folder);
      const binary = path.join(folder, 'engine');
      writeFileSync(binary, `#!${process.execPath}\n${FAKE_ENGINE}\n`, { mode: 0o755 });
      const server = await startTypedServer({}, { binary });
      servers.push(server);
      expect(await call(textOf(server.environment[TYPED_SERVER_VARIABLE]), 'argv')).toEqual({
        status: 0,
        stderr: SERVE,
      });
    },
  );

  it('closes a server that never started an engine, and says so when it cannot close', async () => {
    await started();
    const server = servers.splice(0).at(0);
    await server?.close();
    await expect(server?.close()).rejects.toThrow('The typed engine server did not close');
  });

  it.skipIf(process.platform === 'win32')(
    'says why it could not make a socket folder',
    async () => {
      vi.stubEnv('TMPDIR', path.join(tmpdir(), 'nitpicker-missing-folder', 'inside'));
      const server = await startTypedServer({}, { binary: process.execPath });
      expect([server.environment, server.failure?.split(':')[0]]).toEqual([{}, 'Error']);
    },
  );
});

describe('large lines', () => {
  it('reads a job line that arrives in many pieces', async () => {
    const address = await started();
    const answer = await callInPieces(address, 8e6);
    expect(answer.stderr.split(' pid ')[0]).toBe('pieces');
  });

  it('passes on an answer that arrives in many pieces', async () => {
    const address = await started();
    const answer = await call(address, 'big');
    expect(answer.stderr).toHaveLength(4e6);
  });
});
