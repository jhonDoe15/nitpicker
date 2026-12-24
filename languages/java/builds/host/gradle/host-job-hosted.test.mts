import type * as ChildProcess from 'node:child_process';
import { chmodSync, existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { Readable } from 'node:stream';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { fieldOf, parseJson, textOf } from '../../../../../shared/values/readers.mts';
import { HOST_CONFIG_FILE } from '../config/host-config.mts';
import { HOSTS_VARIABLE } from '../config/host-environment.config.mts';
import { PENDING_FILE } from './gradle-hosts.mts';
import { answer } from './host-job.mts';

const connect = vi.hoisted(() =>
  vi.fn<(command: string, args: string[], options: object) => unknown>(),
);

vi.mock('node:child_process', async (importOriginal) => {
  const actual = await importOriginal<typeof ChildProcess>();
  return {
    ...actual,
    spawnSync: (command: string, args: string[], options: object) =>
      command === process.execPath
        ? connect(command, args, options)
        : actual.spawnSync(command, args, options),
  };
});

const roots: string[] = [];
let directory = '';
let java = '';

function temporary(prefix: string): string {
  const root = mkdtempSync(path.join(tmpdir(), prefix));
  roots.push(root);
  return root;
}

function fakeJdk(): string {
  const bin = temporary('nitpicker-hostjob-jdk-');
  const scripts = {
    java: `echo 'openjdk version "21.0.1"' >&2\necho 'java.vendor = probe'\necho 'java.version = 21.0.1'`,
    javac: 'exit 0',
    jdeps: 'exit 0',
  };
  for (const [name, body] of Object.entries(scripts)) {
    writeFileSync(path.join(bin, name), `#!/bin/sh\n${body}\n`);
    chmodSync(path.join(bin, name), 0o755);
  }
  return bin;
}

function written(name: string, value: object): void {
  writeFileSync(path.join(directory, name), JSON.stringify(value));
}

beforeEach(() => {
  directory = temporary('nitpicker-hostjob-');
  chmodSync(directory, 0o700);
  java = fakeJdk();
  vi.stubEnv(HOSTS_VARIABLE, directory);
  vi.stubEnv('XDG_CACHE_HOME', temporary('nitpicker-hostjob-cache-'));
  connect.mockReset().mockReturnValue({
    status: 0,
    stdout: JSON.stringify({ kind: 'result', status: 2, stdout: 'out', stderr: 'err' }),
    stderr: '',
  });
});

afterEach(() => {
  vi.unstubAllEnvs();
  vi.restoreAllMocks();
  for (const root of roots.splice(0)) rmSync(root, { recursive: true, force: true });
});

function configured(): void {
  written(HOST_CONFIG_FILE, { owner: process.pid, classpath: '/none', maxHosts: 4 });
}

function job(more: object = {}): object {
  return {
    java: path.join(java, 'java'),
    jvmArgs: [],
    classpath: [],
    mainClass: 'net.sourceforge.pmd.cli.PmdCli',
    args: ['check'],
    cwd: directory,
    ...more,
  };
}

function sentTimeout(): unknown {
  const input = textOf(fieldOf(connect.mock.calls[0]?.[2], 'input'));
  return fieldOf(parseJson(input), 'timeoutMs');
}

describe('answer in a run with hosts', () => {
  it('answers with the status and output of a hosted run, within the time the build allows', () => {
    configured();
    written(PENDING_FILE, { owner: 1, maxHosts: 4, timeoutMs: 9000 });

    expect(answer('run', job())).toEqual({
      hosted: true,
      status: 2,
      stdout: 'out',
      stderr: 'err',
    });
    expect(sentTimeout()).toBe(9000);
  });

  it('hands a tool job its output file', () => {
    configured();
    const tool = {
      command: path.join(java, 'jdeps'),
      args: ['-s'],
      cwd: directory,
      stdoutFile: '/out.txt',
    };

    expect(answer('tool', tool)).toEqual({
      hosted: true,
      status: 2,
      stdout: 'out',
      stderr: 'err',
    });
    const input = textOf(fieldOf(connect.mock.calls[0]?.[2], 'input'));
    expect(fieldOf(parseJson(input), 'request')).toEqual([
      'tool',
      'warm',
      'jdeps',
      directory,
      '/out.txt',
      '-s',
    ]);
  });

  it('writes the host configuration when the build asks it to prepare', () => {
    written(PENDING_FILE, { owner: 41, maxHosts: 5, timeoutMs: 0 });

    const reply = answer('prepare', { libraries: [], java: path.join(java, 'java') });

    expect(reply).toEqual({ hosted: true, status: 0, stdout: '', stderr: '' });
    const anyString: unknown = expect.any(String);
    expect(parseJson(readFileSync(path.join(directory, HOST_CONFIG_FILE), 'utf8'))).toEqual({
      owner: 41,
      classpath: anyString,
      maxHosts: 5,
    });
    expect(existsSync(path.join(directory, `${HOST_CONFIG_FILE}.${String(process.pid)}`))).toBe(
      false,
    );
  });
});

describe('the host-job program', () => {
  it('answers the job it reads from stdin on stdout', async () => {
    vi.stubEnv(HOSTS_VARIABLE, '');
    const program = path.join(import.meta.dirname, 'host-job.mts');
    const argv = process.argv;
    const output = vi.spyOn(process.stdout, 'write').mockReturnValue(true);
    const stdin = Object.getOwnPropertyDescriptor(process, 'stdin');
    Object.defineProperty(process, 'stdin', {
      configurable: true,
      value: Readable.from([JSON.stringify(job())]),
    });
    process.argv = [process.execPath, program, 'run'];
    try {
      vi.resetModules();
      await import('./host-job.mts');

      expect(output).toHaveBeenCalledWith('{"hosted":false}');
    } finally {
      process.argv = argv;
      Object.defineProperty(process, 'stdin', { ...stdin });
    }
  });
});
