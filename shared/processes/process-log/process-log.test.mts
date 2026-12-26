import { spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import {
  PROCESS_LOG_VARIABLE,
  PROCESS_PACKAGE_VARIABLE,
  enableProcessLog,
  enterProcessTask,
  scriptName,
  withPreload,
  withProcessPackage,
  type LogHost,
} from './process-log.mts';

const folders: string[] = [];

function scratch(): string {
  const folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-process-log-'));
  folders.push(folder);
  return folder;
}

afterEach(() => {
  for (const folder of folders.splice(0)) {
    rmSync(folder, { recursive: true, force: true });
  }
});

const MEASURED_FIELDS = ['wallMs', 'userCpuMs', 'systemCpuMs', 'peakRssMb'];

function measuredFieldsZeroed(file: string, fields: readonly string[]): Record<string, unknown> {
  const value: unknown = JSON.parse(readFileSync(file, 'utf8').trim().split('\n').pop() ?? '');
  const line: Record<string, unknown> =
    typeof value === 'object' && value !== null ? Object.fromEntries(Object.entries(value)) : {};
  expect(fields.map((field) => typeof line[field])).toEqual(fields.map(() => 'number'));
  return { ...line, ...Object.fromEntries(fields.map((field) => [field, 0])) };
}

type FakeHost = LogHost & { readonly exits: (() => void)[] };

function fakeHost(env: NodeJS.ProcessEnv): FakeHost {
  const exits: (() => void)[] = [];
  const usage = { userCPUTime: 1_500_000, systemCPUTime: 250_000, maxRSS: 204_800 };
  return {
    argv: [process.execPath, path.resolve('core/project-worker.mts')],
    cwd: () => '/work/repo',
    env,
    pid: 42,
    ppid: 7,
    exits,
    resourceUsage: () => ({ ...process.resourceUsage(), ...usage }),
    once(event: string, listener: () => void) {
      if (event === 'exit') {
        exits.push(listener);
      }
      return process;
    },
  };
}

describe('scriptName', () => {
  it('names a script by its path inside the package, and keeps others whole', () => {
    expect(scriptName('/pkg/core/bin.mts', '/pkg')).toBe('core/bin.mts');
    expect(scriptName('/elsewhere/tool.js', '/pkg')).toBe('/elsewhere/tool.js');
    expect(scriptName(undefined, '/pkg')).toBe('eval');
  });
});

describe('withPreload', () => {
  it('adds the preload once and keeps the other options', () => {
    const once = withPreload('--max-old-space-size=4096');
    expect(once).toMatch(
      /^--max-old-space-size=4096 --import=file:.*process-log-preload\.m[jt]s$/u,
    );
    expect(withPreload(once)).toBe(once);
    expect(withPreload(undefined)).toBe(once.replace('--max-old-space-size=4096 ', ''));
  });
});

describe('withProcessPackage', () => {
  it('labels the environment only while the log is on', () => {
    expect(withProcessPackage({}, 'packages/a')).toEqual({});
    expect(withProcessPackage({ [PROCESS_LOG_VARIABLE]: '/log' }, 'packages/a')).toEqual({
      [PROCESS_LOG_VARIABLE]: '/log',
      [PROCESS_PACKAGE_VARIABLE]: 'packages/a',
    });
  });
});

describe('enableProcessLog', () => {
  it('changes nothing when the variable is unset', () => {
    const host = fakeHost({ NODE_OPTIONS: '--trace-warnings' });
    enableProcessLog(host);
    expect(host.env).toEqual({ NODE_OPTIONS: '--trace-warnings' });
    expect(host.exits).toEqual([]);
  });

  it('appends one line for the process when it exits, creating the folder', () => {
    const file = path.join(scratch(), 'logs', 'processes.jsonl');
    const host = fakeHost({ [PROCESS_LOG_VARIABLE]: file });
    enableProcessLog(host);
    expect(host.env['NODE_OPTIONS']).toBe(withPreload(undefined));
    const second = fakeHost({ [PROCESS_LOG_VARIABLE]: file });
    enableProcessLog(second);
    expect(second.exits).toEqual([]);
    for (const exit of host.exits) {
      exit();
    }
    expect(measuredFieldsZeroed(file, ['wallMs'])['packages']).toEqual(['/work/repo']);
    host.env[PROCESS_PACKAGE_VARIABLE] = 'packages/labelled';
    for (const exit of host.exits) {
      exit();
    }
    expect(measuredFieldsZeroed(file, ['wallMs'])['packages']).toEqual(['packages/labelled']);
    enterProcessTask({ [PROCESS_PACKAGE_VARIABLE]: 'packages/a' }, '/work/repo/a', host);
    enterProcessTask({}, '/work/repo/b', host);
    expect(host.env[PROCESS_PACKAGE_VARIABLE]).toBeUndefined();
    for (const exit of host.exits) {
      exit();
    }
    expect(measuredFieldsZeroed(file, ['wallMs'])).toEqual({
      script: 'core/project-worker.mts',
      pid: 42,
      parent: 7,
      packages: ['packages/a', '/work/repo/b'],
      tasks: 2,
      wallMs: 0,
      userCpuMs: 1500,
      systemCpuMs: 250,
      peakRssMb: 200,
    });
  });
});

describe('enterProcessTask', () => {
  it('labels the process environment for the task, and clears a label the task does not have', () => {
    const env: NodeJS.ProcessEnv = {};
    enterProcessTask({ [PROCESS_PACKAGE_VARIABLE]: 'packages/c' }, '/work/repo/c', { env });
    expect(env[PROCESS_PACKAGE_VARIABLE]).toBe('packages/c');
    enterProcessTask({}, '/work/repo/d', { env });
    expect(env).toEqual({});
  });
});

describe('process log preload', () => {
  it('records a child Node process that inherits the environment', () => {
    const file = path.join(scratch(), 'processes.jsonl');
    const result = spawnSync(process.execPath, ['--eval', 'process.exitCode = 0'], {
      env: {
        ...process.env,
        [PROCESS_LOG_VARIABLE]: file,
        [PROCESS_PACKAGE_VARIABLE]: 'packages/child',
        NODE_OPTIONS: withPreload(undefined),
      },
      encoding: 'utf8',
      timeout: 10_000,
    });
    expect(result.stderr).toBe('');
    expect(measuredFieldsZeroed(file, MEASURED_FIELDS)).toEqual({
      script: 'eval',
      pid: result.pid,
      parent: process.pid,
      packages: ['packages/child'],
      tasks: 0,
      wallMs: 0,
      userCpuMs: 0,
      systemCpuMs: 0,
      peakRssMb: 0,
    });
  });
});
