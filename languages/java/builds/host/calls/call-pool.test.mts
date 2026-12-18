import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { afterEach, describe, expect, it } from 'vitest';
import { callPool, type CallPool } from './call-pool.mts';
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
  return { url: TARGETS, name, arguments: args, environment: {}, ...more };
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
        environment: { NITPICKER_CALL_BASE: null },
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

    expect(reply).toMatchObject({ status: 0, value: 'finished', stdout: 'beside\npartial' });
  });

  it('turns a thrown error and an exit code into the status of that call only', async () => {
    const pool = started();

    const thrown = await pool.run(request('failing', ['no plan']), TIMEOUT_MS);
    const coded = await pool.run(request('exitCode', [4]), TIMEOUT_MS);
    const next = await pool.run(request('later', [21]), TIMEOUT_MS);

    expect(thrown).toMatchObject({ status: 1, message: 'no plan' });
    expect(thrown.stderr).toContain('Error: no plan');
    expect(coded.status).toBe(4);
    expect(next).toMatchObject({ status: 0, value: 42 });
  });

  it('fails only the call whose server died, and starts a new server for the next one', async () => {
    const pool = started();

    const crashed = await pool.run(request('crashing', []), TIMEOUT_MS);
    const next = await pool.run(request('later', [2]), TIMEOUT_MS);

    expect(crashed.status).toBe(1);
    expect(crashed.message).toContain('the Node call host ended (exit code 3)');
    expect(next).toMatchObject({ status: 0, value: 4 });
  });

  it('runs calls at once on several servers and ends a call that runs past its time', async () => {
    const pool = started();

    const [stalled, quick] = await Promise.all([
      pool.run(request('stalled', []), 300),
      pool.run(request('later', [5]), TIMEOUT_MS),
    ]);

    expect(stalled.status).toBe(1);
    expect(stalled.message).toContain('ran past 300 ms');
    expect(quick).toMatchObject({ status: 0, value: 10 });
  });

  it('fails a call to a function the module does not have', async () => {
    const reply = await started().run(request('missing', []), TIMEOUT_MS);

    expect(reply).toMatchObject({ status: 1, message: `${TARGETS} has no function missing` });
  });

  it('keeps a line that looks like another reply in the call output and answers the call itself', async () => {
    const pool = started();

    const forged = await pool.run(request('forged', []), TIMEOUT_MS);
    const next = await pool.run(request('later', [3]), TIMEOUT_MS);

    expect(forged).toMatchObject({ status: 0, value: 'real' });
    expect(forged.stdout).toContain('"value":"fake"');
    expect(next).toMatchObject({ status: 0, value: 6 });
  });

  it('fails a call whose value or stderr file cannot be used, and serves the next call', async () => {
    const pool = started();

    const unsent = await pool.run(request('bigValue', []), TIMEOUT_MS);
    const unopened = await pool.run(
      request('logged', ['text'], { stderr: '/nonexistent/folder/call.log' }),
      TIMEOUT_MS,
    );
    const next = await pool.run(request('later', [1]), TIMEOUT_MS);

    expect(unsent.status).toBe(1);
    expect(unsent.message).toContain('the reply cannot be sent');
    expect(unopened.status).toBe(1);
    expect(unopened.message).toContain('ENOENT');
    expect(next).toMatchObject({ status: 0, value: 2 });
  });

  it('puts the environment, folder and exit code a call changed back for the next call', async () => {
    const pool = started();

    await pool.run(request('leaking', []), TIMEOUT_MS);
    const next = await pool.run(request('state', []), TIMEOUT_MS);

    expect(next).toMatchObject({ status: 0, value: { leak: '(unset)', cwd: process.cwd() } });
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

    expect(reply).toMatchObject({ status: 1, unserved: true });
  });
});
