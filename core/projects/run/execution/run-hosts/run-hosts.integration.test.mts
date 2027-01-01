import { existsSync, mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { Socket } from 'node:net';
import path from 'node:path';
import { afterAll, describe, expect, it, vi } from 'vitest';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import {
  RUN_ALONE_STATUS,
  RUN_HOSTS_VARIABLE,
  runOnRunHost,
} from '../../../../../shared/processes/run-hosts/run-host-client.mts';
import { createWeightedSemaphore } from '../../../../diff/execution/capacity.mts';
import { startRunHosts, withPackageSlot } from './run-hosts.mts';

function exchange(address: string, chunks: readonly string[]): Promise<string> {
  return new Promise<string>((resolve, reject) => {
    const received: string[] = [];
    const socket = new Socket();
    const send = chunks.reduceRight<() => void>(
      (next, chunk) => () => {
        socket.write(chunk, () => {
          setImmediate(() => {
            setImmediate(next);
          });
        });
      },
      () => undefined,
    );
    socket.setEncoding('utf8');
    socket.on('data', (chunk: string) => received.push(chunk));
    socket.on('error', reject);
    socket.on('close', () => {
      resolve(received.join(''));
    });
    socket.on('connect', send);
    socket.connect(address);
  });
}

const directory = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-run-hosts-')));
const one = path.join(directory, 'one');
const two = path.join(directory, 'two');
mkdirSync(one);
mkdirSync(two);

function script(name: string, source: string): string {
  const file = path.join(directory, name);
  writeFileSync(file, source);
  return file;
}

const probe = script(
  'probe.mjs',
  `export async function hostedRun(args, output, environment) {
  output.stdout.write(\`\${process.pid} \${environment.PROBE} \${process.cwd()} \${args.join(',')}\`);
  output.stderr.write('note');
  return Number(args[0] ?? 0);
}
`,
);

const sleeper = script(
  'sleeper.mjs',
  'export async function hostedRun() { await new Promise(() => setInterval(() => {}, 1000)); }',
);

afterAll(() => {
  rmSync(directory, { recursive: true, force: true });
});

function request(address: string, cwd: string, args: readonly string[], scriptFile = probe) {
  return runOnRunHost({
    script: scriptFile,
    args,
    cwd,
    env: { PATH: process.env['PATH'], PROBE: path.basename(cwd), [RUN_HOSTS_VARIABLE]: address },
    timeoutMs: 30_000,
  });
}

async function withHosts(check: (address: string) => Promise<void>): Promise<void> {
  const hosts = await startRunHosts({});
  try {
    await check(hosts.environment[RUN_HOSTS_VARIABLE] ?? '');
  } finally {
    await hosts.close();
  }
}

describe("the run's shared hosts", () => {
  it('returns a granted slot when the socket closes before launch', async () => {
    const slots = createWeightedSemaphore(1);
    const socket = new Socket();
    const launch = vi.fn();
    withPackageSlot(socket, slots, launch);
    socket.destroy();
    await Promise.resolve();
    expect(launch).not.toHaveBeenCalled();
    const free = await slots.tryAcquireKept(1);
    expect(free).toBeTypeOf('function');
    free?.();
  });

  it('closes cleanly when a client ends without sending a request', async () => {
    await withHosts(async (address) => {
      const closed = new Promise<boolean>((resolve, reject) => {
        const socket = new Socket();
        socket.on('error', reject);
        socket.on('close', (failed) => {
          resolve(failed);
        });
        socket.on('connect', () => {
          socket.end();
        });
        socket.connect(address);
      });
      await expect(closed).resolves.toBe(false);
    });
  });

  it('escalates from SIGTERM to SIGKILL after half-close when a host ignores SIGTERM', async () => {
    const stubborn = script(
      'stubborn.mjs',
      `import { writeFileSync } from 'node:fs';
export async function hostedRun(args) {
  process.on('SIGTERM', () => {});
  writeFileSync(args[0], String(process.pid));
  await new Promise(() => setInterval(() => {}, 1000));
}`,
    );
    const ready = path.join(directory, 'stubborn.pid');
    const stdoutFile = path.join(directory, 'stubborn.out');
    writeFileSync(stdoutFile, '');
    await withHosts(async (address) => {
      const received: string[] = [];
      const socket = new Socket();
      socket.setEncoding('utf8');
      socket.on('data', (chunk: string) => received.push(chunk));
      const closed = new Promise<string>((resolve, reject) => {
        socket.on('error', reject);
        socket.on('close', () => {
          resolve(received.join(''));
        });
      });
      socket.connect(address);
      socket.write(
        `${JSON.stringify({ script: stubborn, args: [ready], cwd: one, stdoutFile })}\n`,
      );
      await vi.waitFor(
        () => {
          expect(existsSync(ready)).toBe(true);
        },
        { timeout: 10_000 },
      );
      socket.end();
      expect(fieldOf(JSON.parse(await closed), 'signal')).toBe('SIGKILL');
    });
  });

  it('answer a request that names no script or output file without starting a host', async () => {
    await withHosts(async (address) => {
      expect(await exchange(address, ['{"script":""}\n'])).toBe(
        '{"stderr":"the request names no script or output file"}\n',
      );
    });
  });

  it('answer with the failure when the output file cannot be prepared', async () => {
    await withHosts(async (address) => {
      const first = await request(address, one, ['0']);
      const line = JSON.stringify({ script: probe, stdoutFile: path.join(directory, 'no', 'out') });
      const answer = await exchange(address, [`${line}\n`]);

      const next = await request(address, one, ['0']);
      expect(first?.status).toBe(0);
      expect(next?.stdout).toBe(first?.stdout);
      expect(answer).toMatch(/^\{"stderr":"Error: ENOENT: no such file or directory[^\n]*\}\n$/u);
    });
  });

  it('read a request that arrives in several pieces', async () => {
    await withHosts(async (address) => {
      const stdoutFile = path.join(directory, 'pieces-out');
      writeFileSync(stdoutFile, '');
      const line = JSON.stringify({ script: probe, args: ['0'], cwd: one, stdoutFile });
      const answer = await exchange(address, [line.slice(0, 10), `${line.slice(10)}\n`]);

      expect(answer).toBe('{"status":0,"stderr":"note"}\n');
    });
  });

  it('start without hosts when no socket can be made', async () => {
    vi.stubEnv('TMPDIR', path.join(directory, 'missing-temporary-folder'));
    try {
      expect((await startRunHosts({})).environment).toEqual({});
    } finally {
      vi.unstubAllEnvs();
    }
  });

  it('run one script for packages in different folders on the same host, one after another', async () => {
    const hosts = await startRunHosts({});
    const address = hosts.environment[RUN_HOSTS_VARIABLE] ?? '';
    try {
      const first = await request(address, one, ['0', 'a']);
      const second = await request(address, two, ['3', 'b']);
      const [firstPid, ...firstRest] = (first?.stdout ?? '').split(' ');
      const [secondPid, ...secondRest] = (second?.stdout ?? '').split(' ');
      expect(firstRest).toEqual(['one', one, '0,a']);
      expect(secondRest).toEqual(['two', two, '3,b']);
      expect(secondPid).toBe(firstPid);
      expect([first?.status, first?.stderr, second?.status]).toEqual([0, 'note', 3]);
    } finally {
      await hosts.close();
    }
  });

  it('keeps the other run warm when one of two overlapping runs closes', async () => {
    await withHosts(async (outer) => {
      const first = await request(outer, one, ['0']);
      const pid = first?.stdout.split(' ')[0];
      expect(pid).toMatch(/^\d+$/u);
      await withHosts(async (inner) => {
        const other = await request(inner, one, ['0']);
        expect(other?.stdout.split(' ')[0]).not.toBe(pid);
      });
      const last = await request(outer, two, ['0']);
      expect(last?.stdout.split(' ')[0]).toBe(pid);
    });
  });

  it('pass on the status that asks for a process of its own', async () => {
    const hosts = await startRunHosts({});
    try {
      const answer = await request(hosts.environment[RUN_HOSTS_VARIABLE] ?? '', one, [
        String(RUN_ALONE_STATUS),
      ]);
      expect(answer?.status).toBe(RUN_ALONE_STATUS);
    } finally {
      await hosts.close();
    }
  });

  it('report a task that runs past its limit as failed, not as no answer', async () => {
    const hosts = await startRunHosts({});
    try {
      const answer = await runOnRunHost({
        script: sleeper,
        args: [],
        cwd: one,
        env: {
          PATH: process.env['PATH'],
          [RUN_HOSTS_VARIABLE]: hosts.environment[RUN_HOSTS_VARIABLE],
        },
        timeoutMs: 1_000,
      });
      expect(answer).toEqual({
        status: undefined,
        signal: undefined,
        stdout: '',
        stderr: "the run's host gave no answer in 1000 ms",
      });
    } finally {
      await hosts.close();
    }
  });

  it('leave the work to the caller when the run has no hosts or they are switched off', async () => {
    expect(
      await runOnRunHost({ script: probe, args: [], cwd: one, env: {}, timeoutMs: 1_000 }),
    ).toBe(undefined);
    const off = await startRunHosts({ [RUN_HOSTS_VARIABLE]: 'off' });
    expect(off.environment).toEqual({});
    const gone = await runOnRunHost({
      script: probe,
      args: [],
      cwd: one,
      env: { [RUN_HOSTS_VARIABLE]: path.join(directory, 'missing-socket') },
      timeoutMs: 1_000,
    });
    expect(gone).toBeUndefined();
  });
});
