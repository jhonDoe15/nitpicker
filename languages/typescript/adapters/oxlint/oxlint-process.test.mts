import { readFileSync } from 'node:fs';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { RunHostAnswer } from '../../../../shared/processes/run-hosts/run-host-client.mts';
import {
  hostedJson,
  oxlintBinary,
  packagedOxlint,
  oxlintCommand,
  spawnCollected,
  spawnJsonAsync,
  tsgolintBinary,
  withEngineHint,
} from './oxlint-process.mts';
import { findEngine } from '../../../../shared/engine/engine-binary.mts';
import { fieldOf, parseJson, textOf } from '../../../../shared/values/readers.mts';
import { linkSentence } from '../../../../shared/messages/test-support/link-sentence.mts';

const runOnRunHost =
  vi.fn<typeof import('../../../../shared/processes/run-hosts/run-host-client.mts').runOnRunHost>();

describe('the engine hint on an oxlint failure', () => {
  it('suggests the ESLint engine when the failure may be the engine', () => {
    expect(withEngineHint('oxlint crashed')).toBe(
      'oxlint crashed\nSet "tools": { "eslint": { "engine": "eslint" } } in nitpicker.config.json to lint with ESLint instead.\n' +
        textOf(linkSentence('engineUnavailable')),
    );
  });

  it('leaves a failure that names the config file alone, since switching engines cannot fix it', () => {
    const detail =
      'oxlint planning failed: nitpicker.config.json "exceptions" name unknown rules: formatjs/enforce-id';

    expect(withEngineHint(detail)).toBe(detail);
  });
});

describe('the oxlint a lint runs', () => {
  const engine = findEngine(process.env);
  const packaged = { command: process.execPath, prefix: [oxlintBinary()] };

  it('is the one linked into the engine when the config loads no JavaScript plugin', () => {
    expect(oxlintCommand(process.env)).toEqual({ command: engine, prefix: ['oxlint'] });
  });

  it('is the package one for JavaScript plugins, and without an engine', () => {
    expect(packagedOxlint()).toEqual(packaged);
    expect(oxlintCommand({ ...process.env, NITPICKER_ENGINE: 'off' })).toEqual(packaged);
  });

  it('has the version of the package, which the findings cache is keyed by', async () => {
    const { command, prefix } = oxlintCommand(process.env);
    const manifest: unknown = parseJson(
      readFileSync(new URL('../../../../package.json', import.meta.url), 'utf8'),
    );

    const { stdout } = await spawnCollected(command, [...prefix, '--version'], {
      cwd: process.cwd(),
      env: process.env,
      maxBuffer: 1024,
      timeoutMs: 10_000,
    });

    expect(stdout.trim()).toBe(
      `Version: ${textOf(fieldOf(fieldOf(manifest, 'dependencies'), 'oxlint'))}`,
    );
  });
});

describe('a collected subprocess', () => {
  const run = (script: string, limits: { readonly timeoutMs?: number } = {}) =>
    spawnCollected(process.execPath, ['-e', script], {
      cwd: process.cwd(),
      env: process.env,
      maxBuffer: 1024,
      timeoutMs: 10_000,
      ...limits,
    });

  it('returns the exit status and both output streams', async () => {
    expect(
      await run('process.stdout.write("out"); process.stderr.write("err"); process.exitCode = 1;'),
    ).toEqual({ status: 1, signal: undefined, error: undefined, stdout: 'out', stderr: 'err' });
  });

  it.skipIf(process.platform === 'win32')('reports the signal that ended a process', async () => {
    const result = await run("process.kill(process.pid, 'SIGKILL')");

    expect([result.status, result.signal]).toEqual([null, 'SIGKILL']);
  });

  it('stops a process that runs past its deadline and reports ETIMEDOUT', async () => {
    const result = await run('setTimeout(() => {}, 60_000);', { timeoutMs: 200 });

    expect(result.error?.code).toBe('ETIMEDOUT');
  });

  it('stops a process that writes more than the output limit and reports ENOBUFS', async () => {
    const result = await run('process.stdout.write("x".repeat(4096));');

    expect(result.error?.code).toBe('ENOBUFS');
  });
});

describe('a collected subprocess that keeps writing after it was told to stop', () => {
  it.skipIf(process.platform === 'win32')('reports the overflow once', async () => {
    const script =
      "process.on('SIGTERM', () => {}); const chunk = 'x'.repeat(4096);" +
      'process.stdout.write(chunk); setInterval(() => process.stdout.write(chunk), 20);' +
      'setTimeout(() => process.exit(0), 500);';
    const result = await spawnCollected(process.execPath, ['-e', script], {
      cwd: process.cwd(),
      env: process.env,
      maxBuffer: 1024,
      timeoutMs: undefined,
    });

    expect(result.error?.code).toBe('ENOBUFS');
  });
});

describe('a JSON subprocess', () => {
  const run = (script: string, timeoutMs = 10_000) =>
    spawnJsonAsync(['-e', script], {
      cwd: process.cwd(),
      env: process.env,
      context: 'probe run',
      timeoutMs,
    });

  it('parses what the process prints', async () => {
    expect(await run('process.stdout.write(\'{"a":1}\')')).toEqual({ a: 1 });
  });

  it('fails with the process error when it cannot finish', async () => {
    await expect(run('setTimeout(() => {}, 60_000);', 200)).rejects.toThrow(
      `probe run failed: spawn ${process.execPath} ETIMEDOUT`,
    );
  });

  it.skipIf(process.platform === 'win32')('names the signal without the engine hint', async () => {
    await expect(run("process.kill(process.pid, 'SIGKILL')")).rejects.toThrow(
      'probe run was killed by SIGKILL (usually the out-of-memory killer; ' +
        'run fewer jobs at once with NITPICKER_MAX_PARALLEL or give the job more memory): ' +
        'no diagnostic output',
    );
  });

  it('adds the engine hint to an unexplained exit', async () => {
    await expect(run('process.exitCode = 1;')).rejects.toThrow(
      'probe run exited with 1: no diagnostic output\nSet "tools": { "eslint": { "engine": "eslint" } }',
    );
  });

  it('shows the output of a process that prints something that is not JSON', async () => {
    await expect(run('process.stdout.write("nope")')).rejects.toThrow(
      'probe run did not produce valid JSON: nope',
    );
  });
});

describe('a JSON script that runs on a shared host of the run', () => {
  const run = {
    cwd: process.cwd(),
    env: process.env,
    context: 'probe run',
    timeoutMs: undefined,
    host: runOnRunHost,
  };
  const printed = ['-e', 'process.stdout.write(\'{"own":true}\')'];

  function answered(answer: Partial<RunHostAnswer>): void {
    runOnRunHost.mockResolvedValue({
      status: 0,
      signal: undefined,
      stdout: '',
      stderr: '',
      ...answer,
    });
  }

  beforeEach(() => {
    runOnRunHost.mockReset();
    runOnRunHost.mockResolvedValue(undefined);
  });

  it('starts a process of its own when the run has no hosts', async () => {
    expect(await hostedJson(printed, { ...run, env: {} })).toEqual({ own: true });
  });

  it('asks the host for the script with the arguments after it and a day without a limit', async () => {
    answered({ stdout: '{"hosted":1}' });

    expect(await hostedJson(['plan.mts', 'a', 'b'], run)).toEqual({ hosted: 1 });

    const [request] = runOnRunHost.mock.calls[0] ?? [];
    expect([request?.script, request?.args, request?.timeoutMs]).toEqual([
      'plan.mts',
      ['a', 'b'],
      24 * 60 * 60 * 1000,
    ]);
  });

  it('keeps the deadline of the run and accepts the statuses the run names', async () => {
    answered({ status: 1, stdout: '{"hosted":2}' });

    expect(
      await hostedJson(['plan.mts'], { ...run, timeoutMs: 5000, acceptedStatuses: [1] }),
    ).toEqual({
      hosted: 2,
    });
    expect(runOnRunHost.mock.calls[0]?.[0].timeoutMs).toBe(5000);
  });

  it('fails with the diagnostics of a status the run does not accept', async () => {
    answered({ status: 3, stderr: 'broken\n' });

    await expect(hostedJson(['plan.mts'], run)).rejects.toThrow('probe run exited with 3: broken');
  });

  it.each([
    [
      'names the signal that ended the host',
      'SIGKILL' as const,
      "probe run failed on the run's host (SIGKILL): lost",
    ],
    ['has no signal to name', undefined, "probe run failed on the run's host: lost"],
  ])('%s', async (_, signal, message) => {
    answered({ status: undefined, signal, stderr: ' lost \n' });

    await expect(hostedJson(['plan.mts'], run)).rejects.toThrow(message);
  });
});

describe('the type-aware engine binary on Windows', () => {
  it('asks for the Windows package when it is missing', () => {
    const platform = Object.getOwnPropertyDescriptor(process, 'platform');
    Object.defineProperty(process, 'platform', { value: 'win32' });
    try {
      expect(() => tsgolintBinary()).toThrow(
        `The type-aware lint rules need @oxlint-tsgolint/win32-${process.arch}, which is not installed.`,
      );
    } finally {
      Object.defineProperty(process, 'platform', platform ?? { value: process.platform });
    }
  });
});
