import { chmodSync, existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { Readable } from 'node:stream';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { parseJson } from '../../../../../shared/values/readers.mts';
import { HOST_CONFIG_FILE } from '../config/host-config.mts';
import { HOSTS_VARIABLE, TRACE_VARIABLE } from '../config/host-environment.config.mts';
import {
  type AnsweringHost,
  answeringHost,
  configureHosts,
} from '../client/__tests__/test-support/answering-host.mts';
import { stopAllHosts } from '../session/host-session.mts';
import { PENDING_FILE } from './gradle-hosts.mts';
import { answer } from './host-job.mts';

const roots: string[] = [];
let directory = '';
let host: AnsweringHost;

function temporary(prefix: string): string {
  const root = mkdtempSync(path.join(tmpdir(), prefix));
  roots.push(root);
  return root;
}

function written(name: string, value: object): void {
  writeFileSync(path.join(directory, name), JSON.stringify(value));
}

beforeEach(() => {
  host = answeringHost(temporary('nph-'));
  directory = host.hosts;
  for (const name of ['javac', 'jdeps']) {
    const file = path.join(path.dirname(host.java), name);
    writeFileSync(file, '#!/bin/sh\nexit 0\n');
    chmodSync(file, 0o755);
  }
  vi.stubEnv(HOSTS_VARIABLE, directory);
  vi.stubEnv('XDG_CACHE_HOME', temporary('nitpicker-hostjob-cache-'));
});

afterEach(() => {
  stopAllHosts(directory);
  vi.unstubAllEnvs();
  vi.restoreAllMocks();
  for (const root of roots.splice(0)) rmSync(root, { recursive: true, force: true });
});

function job(more: object = {}): object {
  return {
    java: host.java,
    jvmArgs: [],
    classpath: [],
    mainClass: 'net.sourceforge.pmd.cli.PmdCli',
    args: ['check'],
    cwd: directory,
    ...more,
  };
}

describe('answer in a run with hosts', () => {
  it('answers with the status and output of a hosted run', () => {
    configureHosts(directory);

    expect(answer('run', job())).toEqual({
      hosted: true,
      status: 3,
      stdout: JSON.stringify([
        'run',
        'warm',
        'net.sourceforge.pmd.cli.PmdCli',
        directory,
        '',
        'check',
      ]),
      stderr: 'err',
    });
  });

  it('ends a hosted run after the time the build allows', () => {
    const trace = path.join(directory, 'trace.log');
    vi.stubEnv(TRACE_VARIABLE, trace);
    configureHosts(directory);
    written(PENDING_FILE, { owner: 1, maxHosts: 4, timeoutMs: 2000 });

    expect(answer('run', job({ args: ['hang'] }))).toEqual({ hosted: false });
    expect(readFileSync(trace, 'utf8')).toBe('hosted net.sourceforge.pmd.cli.PmdCli\n');
  });

  it('hands a tool job its output file', () => {
    configureHosts(directory);
    const tool = {
      command: path.join(path.dirname(host.java), 'jdeps'),
      args: ['-s'],
      cwd: directory,
      stdoutFile: '/out.txt',
    };

    expect(answer('tool', tool)).toEqual({
      hosted: true,
      status: 3,
      stdout: JSON.stringify(['tool', 'warm', 'jdeps', directory, '/out.txt', '-s']),
      stderr: 'err',
    });
  });

  it('writes the host configuration when the build asks it to prepare', () => {
    written(PENDING_FILE, { owner: 41, maxHosts: 5, timeoutMs: 0 });

    const reply = answer('prepare', { libraries: [], java: host.java });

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
