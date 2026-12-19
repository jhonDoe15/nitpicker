import { chmodSync, existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { callPool, type CallPool } from './call-pool.mts';
import { CALL_DONE } from './call-protocol.mts';
import type { PoolRequest } from './call-pool.mts';

const TARGETS = pathToFileURL(path.join(import.meta.dirname, 'test-support/call-targets.mts')).href;
const TIMEOUT_MS = 20_000;
const pools: CallPool[] = [];
const roots: string[] = [];

afterEach(() => {
  for (const pool of pools.splice(0)) {
    pool.stop();
  }
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

function started(): CallPool {
  const pool = callPool({ environment: { ...process.env, NITPICKER_CALL_BASE: 'base' } });
  pools.push(pool);
  return pool;
}

function request(
  name: string,
  args: readonly unknown[],
  more: Partial<PoolRequest> = {},
): PoolRequest {
  return {
    url: TARGETS,
    name,
    arguments: args,
    environment: {},
    unset: [],
    replaceEnvironment: false,
    ...more,
  };
}

describe('callPool', () => {
  it('runs each call with its own environment and puts the server environment back after it', async () => {
    const pool = started();

    const changed = await pool.run(
      request('environmentValue', ['NITPICKER_CALL_BASE'], {
        environment: { NITPICKER_CALL_BASE: 'call' },
      }),
      TIMEOUT_MS,
    );
    const removed = await pool.run(
      request('environmentValue', ['NITPICKER_CALL_BASE'], {
        unset: ['NITPICKER_CALL_BASE'],
      }),
      TIMEOUT_MS,
    );
    const restored = await pool.run(
      request('environmentValue', ['NITPICKER_CALL_BASE']),
      TIMEOUT_MS,
    );

    expect([changed.value, removed.value, restored.value]).toEqual(['call', '(unset)', 'base']);
  });

  it('keeps the stderr of a call in its reply, or in the file the call names', async () => {
    const pool = started();
    const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-calls-'));
    roots.push(root);
    const file = path.join(root, 'call.log');

    const kept = await pool.run(request('logged', ['kept text\n']), TIMEOUT_MS);
    const filed = await pool.run(request('logged', ['filed text\n'], { stderr: file }), TIMEOUT_MS);

    expect(kept.stderr).toBe('kept text\nconsole line\n');
    expect(filed.stderr).toBe('');
    expect(readFileSync(file, 'utf8')).toBe('filed text\nconsole line\n');
  });

  it('passes stdout through ahead of the reply, also when the call left a line open', async () => {
    const reply = await started().run(request('beside', []), TIMEOUT_MS);

    expect(reply).toEqual({ status: 0, value: 'finished', stderr: '', stdout: 'beside\npartial' });
  });

  it('turns a thrown error and an exit code into the status of that call only', async () => {
    const pool = started();

    const thrown = await pool.run(request('failing', ['no plan']), TIMEOUT_MS);
    const coded = await pool.run(request('exitCode', [4]), TIMEOUT_MS);
    const next = await pool.run(request('later', [21]), TIMEOUT_MS);

    const { stderr: thrownStderr, ...thrownRest } = thrown;
    expect(thrownRest).toEqual({ status: 1, message: 'no plan', stdout: '' });
    expect(thrownStderr.split('\n')[0]).toBe('Error: no plan');
    expect(coded).toEqual({ status: 4, stderr: '', stdout: '' });
    expect(next).toEqual({ status: 0, value: 42, stderr: '', stdout: '' });
  });

  it('fails only the call whose server died, and starts a new server for the next one', async () => {
    const pool = started();

    const crashed = await pool.run(request('crashing', []), TIMEOUT_MS);
    const next = await pool.run(request('later', [2]), TIMEOUT_MS);

    expect(crashed).toEqual({
      status: 1,
      message: 'the Node call host ended (exit code 3)',
      stderr: '',
      stdout: '',
    });
    expect(next).toEqual({ status: 0, value: 4, stderr: '', stdout: '' });
  });

  it('runs calls at once on several servers and ends a call that runs past its time', async () => {
    const pool = started();

    const [stalled, quick] = await Promise.all([
      pool.run(request('stalled', []), 300),
      pool.run(request('later', [5]), TIMEOUT_MS),
    ]);

    expect(stalled).toEqual({
      status: 1,
      message: `the call stalled of ${TARGETS} ran past 300 ms`,
      stderr: '',
      stdout: '',
    });
    expect(quick).toEqual({ status: 0, value: 10, stderr: '', stdout: '' });
  });

  it('fails a call to a function the module does not have', async () => {
    const reply = await started().run(request('missing', []), TIMEOUT_MS);

    expect(reply.status).toBe(1);
    expect(reply.message).toBe(`${TARGETS} has no function missing`);
  });

  it('keeps a line that looks like another reply in the call output and answers the call itself', async () => {
    const pool = started();

    const forged = await pool.run(request('forged', []), TIMEOUT_MS);
    const next = await pool.run(request('later', [3]), TIMEOUT_MS);

    expect(forged).toEqual({
      status: 0,
      value: 'real',
      stderr: '',
      stdout: `${CALL_DONE}fake:{"status":0,"value":"fake","stderr":""}\n`,
    });
    expect(next).toEqual({ status: 0, value: 6, stderr: '', stdout: '' });
  });

  it('fails a call whose value or stderr file cannot be used, and serves the next call', async () => {
    const pool = started();

    const unsent = await pool.run(request('bigValue', []), TIMEOUT_MS);
    const unopened = await pool.run(
      request('logged', ['text'], { stderr: '/nonexistent/folder/call.log' }),
      TIMEOUT_MS,
    );
    const next = await pool.run(request('later', [1]), TIMEOUT_MS);

    expect(unsent).toEqual({
      status: 1,
      message: 'the reply cannot be sent: Do not know how to serialize a BigInt',
      stderr: '',
      stdout: '',
    });
    expect(unopened).toEqual({
      status: 1,
      message: "ENOENT: no such file or directory, open '/nonexistent/folder/call.log'",
      stderr: '',
      stdout: '',
    });
    expect(next).toEqual({ status: 0, value: 2, stderr: '', stdout: '' });
  });

  it('puts the environment, folder and exit code a call changed back for the next call', async () => {
    const pool = started();

    await pool.run(request('leaking', []), TIMEOUT_MS);
    const next = await pool.run(request('state', []), TIMEOUT_MS);

    expect(next).toEqual({
      status: 0,
      value: { leak: '(unset)', cwd: process.cwd() },
      stderr: '',
      stdout: '',
    });
  });

  it('replaces the whole environment for a call that asks for it', async () => {
    const reply = await started().run(
      request('environmentValue', ['NITPICKER_CALL_BASE'], {
        environment: { PATH: process.env['PATH'] ?? '' },
        replaceEnvironment: true,
      }),
      TIMEOUT_MS,
    );

    expect(reply.value).toBe('(unset)');
  });

  it('marks a call that no process could take as not served', async () => {
    const pool = callPool({ node: '/nonexistent/node' });
    pools.push(pool);

    const reply = await pool.run(request('later', [1]), TIMEOUT_MS);

    expect(reply).toEqual({
      status: 1,
      message: 'the Node call host could not run: spawn /nonexistent/node ENOENT',
      stderr: '',
      stdout: '',
      unserved: true,
    });
  });

  it('adds what the server wrote to stderr to the failure of a call it dropped', async () => {
    const reply = await started().run(request('crashingLoudly', []), TIMEOUT_MS);

    expect(reply).toEqual({
      status: 1,
      message: 'the Node call host ended (exit code 3): boom',
      stderr: 'boom',
      stdout: '',
    });
  });
});

const FAKE_SERVER = `#!${process.execPath}
const { createInterface } = require('node:readline');
const { writeFileSync } = require('node:fs');
writeFileSync(process.env.FAKE_PID_FILE, String(process.pid));
createInterface({ input: process.stdin }).on('line', (line) => {
  const reply = '\\0nitpicker-call:' + JSON.parse(line).id + ':{"status":0,"value":"ok"}\\nstray\\n';
  process.stdout.write(reply, () => process.exit(0));
});
`;

function isAlive(pid: number): boolean {
  try {
    process.kill(pid, 0);
    return true;
  } catch {
    return false;
  }
}

describe('callPool with a server that answers without stderr and then ends', () => {
  it('reads a reply without stderr, ignores later output, and replaces the ended server', async () => {
    const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-calls-'));
    roots.push(root);
    const node = path.join(root, 'fake-node');
    const pidFile = path.join(root, 'pid');
    writeFileSync(node, FAKE_SERVER);
    chmodSync(node, 0o755);
    const pool = callPool({ node, environment: { ...process.env, FAKE_PID_FILE: pidFile } });
    pools.push(pool);

    const first = await pool.run(request('any', []), TIMEOUT_MS);
    await vi.waitFor(() => {
      if (!existsSync(pidFile) || isAlive(Number(readFileSync(pidFile, 'utf8')))) {
        throw new Error('the fake server is still running');
      }
    });
    await new Promise((resolve) => {
      setImmediate(resolve);
    });
    const second = await pool.run(request('any', []), TIMEOUT_MS);

    expect([first, second]).toEqual([
      { status: 0, value: 'ok', stderr: '', stdout: '' },
      { status: 0, value: 'ok', stderr: '', stdout: '' },
    ]);
  });
});
