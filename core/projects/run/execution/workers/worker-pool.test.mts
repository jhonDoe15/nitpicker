import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { JOB_END_MARKER, JOB_START_MARKER, jobStream } from './job-streams.mts';
import { startWorkerPool } from './worker-pool.mts';

const WORKER = path.join(import.meta.dirname, 'test-support/echo-worker.mts');
const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-worker-pool-'));
const progress: string[] = [];

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

function launchOf(name: string) {
  const job = {
    input: { workingDirectory: name },
    resultFile: path.join(root, `${name}.json`),
  };
  return { label: name, job };
}

function pool() {
  return startWorkerPool({
    workerScript: WORKER,
    environment: process.env,
    progress: { write: (text: string) => progress.push(text) },
  });
}

describe('project worker pool', () => {
  it('runs package jobs one after another in the same worker', async () => {
    const workers = pool();
    const first = await workers.run(launchOf('web'));
    const second = await workers.run(launchOf('api'));
    await workers.close();

    const [, firstPid] = first.stdout.split(' in ');
    expect(first).toEqual({ stdout: `web in ${String(firstPid)}`, stderr: '', exitCode: 0 });
    expect(second).toEqual({ stdout: `api in ${String(firstPid)}`, stderr: '', exitCode: 0 });
    expect(progress).toEqual(['nitpicker: [web] step of web\n', 'nitpicker: [api] step of api\n']);
  });

  it('reports a job whose worker stopped and gives the next job a new worker', async () => {
    const workers = pool();
    const crashed = await workers.run(launchOf('crash'));
    const next = await workers.run(launchOf('docs'));
    await workers.close();

    expect(crashed).toEqual({
      stdout: '',
      stderr: 'stopping\n',
      exitCode: 2,
      error: 'the project run stopped with exit 3 before it finished',
    });
    expect(next.stdout.startsWith('docs in ')).toBe(true);
  });

  it('retires a worker that asks to and runs the next job in a new one', async () => {
    const workers = pool();
    const heavy = await workers.run(launchOf('heavy'));
    const next = await workers.run(launchOf('light'));
    await workers.close();

    const [, heavyPid] = heavy.stdout.split(' in ');
    const [, nextPid] = next.stdout.split(' in ');
    expect(heavy.exitCode).toBe(0);
    expect(nextPid).not.toBe(heavyPid);
  });
});

function collected() {
  const stream = jobStream();
  const output: Buffer[] = [];
  return {
    push: (text: string) => stream.push(Buffer.from(text), (chunk) => output.push(chunk)),
    flush: () => {
      stream.flush((chunk) => output.push(chunk));
    },
    text: () => Buffer.concat(output.splice(0)).toString(),
  };
}

describe('job output streams', () => {
  it('finds the end of a job split across chunks', () => {
    const stream = collected();

    expect(stream.push(`${JOB_START_MARKER}report\n\u0000nitpicker-`)).toBe(false);
    expect(stream.push('job-end\u0000\n')).toBe(true);
    expect(stream.text()).toBe('report\n');
  });

  it('drops output written after a job ended until the next job starts', () => {
    const stream = collected();

    expect(stream.push(`${JOB_START_MARKER}first${JOB_END_MARKER}late`)).toBe(true);
    expect(stream.text()).toBe('first');
    expect(stream.push(` output${JOB_START_MARKER}second${JOB_END_MARKER}`)).toBe(true);
    expect(stream.text()).toBe('second');
  });

  it('hands over output of a worker that stopped before a job started', () => {
    const stream = collected();

    expect(stream.push('cannot load module\n')).toBe(false);
    stream.flush();
    expect(stream.text()).toBe('cannot load module\n');
  });
});
