import { closeSync, mkdtempSync, openSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { PassThrough, Readable, Writable } from 'node:stream';
import { afterAll, describe, expect, it, vi } from 'vitest';
import { type JobStreams, scopeOf, workerStreamsOf, workOnJobs } from '../../../../project-job.mts';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import { JOB_END_MARKER, JOB_START_MARKER, jobStream } from './job-streams.mts';
import { startWorkerPool } from './worker-pool.mts';

const WORKER = path.join(import.meta.dirname, 'test-support/echo-worker.mts');
const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-worker-pool-'));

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

function pool(progress: string[] = []) {
  return startWorkerPool({
    workerScript: WORKER,
    environment: process.env,
    progress: { write: (text: string) => progress.push(text) },
  });
}

describe('project worker pool', () => {
  it('runs package jobs one after another in the same worker', async () => {
    const progress: string[] = [];
    const workers = pool(progress);
    const first = await workers.run(launchOf('web'));
    const second = await workers.run(launchOf('api'));
    await workers.close();

    const [, firstPid] = first.stdout.split(' in ');
    expect(first).toEqual({ stdout: `web in ${String(firstPid)}`, stderr: '', exitCode: 0 });
    expect(second).toEqual({ stdout: `api in ${String(firstPid)}`, stderr: '', exitCode: 0 });
    expect(progress).toEqual(['nitpicker: [web] step of web\n', 'nitpicker: [api] step of api\n']);
  });

  it('drops output a stream writes after its part of the job ended', async () => {
    const workers = pool();
    const finished = await workers.run(launchOf('straggler'));
    await workers.close();

    expect(finished.stdout).toMatch(/^straggler in \d+$/u);
    expect(finished.exitCode).toBe(0);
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

  it('ends its workers on stop and refuses further jobs', async () => {
    const workers = pool();
    const first = await workers.run(launchOf('web'));
    const [, pid] = first.stdout.split(' in ');

    workers.stop();
    const refused = await workers.run(launchOf('api'));
    await workers.close();

    expect(refused).toEqual({ exitCode: 2, stdout: '', stderr: '', error: 'the run was stopped' });
    expect(() => process.kill(Number(pid), 0)).toThrow('ESRCH');
  });

  it('starts a new worker when an idle one has exited', async () => {
    const workers = pool();
    const left = await workers.run(launchOf('leave'));
    const [, leftPid] = left.stdout.split(' in ');
    process.kill(Number(leftPid), 'SIGKILL');
    await vi.waitFor(() => {
      expect(() => process.kill(Number(leftPid), 0)).toThrow('kill ESRCH');
    });
    const next = await workers.run(launchOf('after'));
    await workers.close();

    const [, nextPid] = next.stdout.split(' in ');
    expect(next.exitCode).toBe(0);
    expect(nextPid).not.toBe(leftPid);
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

function jobLine(name: string): string {
  return `${JSON.stringify({
    input: {
      arguments_: [],
      environment: {},
      interactive: false,
      workingDirectory: path.join(root, 'missing'),
    },
    options: {},
    extraCli: {},
    resultFile: path.join(root, `${name}.json`),
  })}\n`;
}

function currentFolderJobLine(name: string): string {
  return `${JSON.stringify({
    input: { arguments_: ['--no-such-option'], environment: {}, interactive: false },
    options: {},
    extraCli: {},
    resultFile: path.join(root, `${name}.json`),
  })}\n`;
}

async function workedOn(
  lines: readonly string[],
  streams: Pick<JobStreams, 'stdout' | 'stderr'>,
): Promise<string> {
  const progressFile = path.join(root, 'progress');
  const progressDescriptor = openSync(progressFile, 'w');
  try {
    await workOnJobs({ input: Readable.from(lines), ...streams, progressDescriptor }, {});
  } finally {
    closeSync(progressDescriptor);
  }
  return readFileSync(progressFile, 'utf8');
}

function collector(): { readonly stream: PassThrough; readonly text: () => string } {
  const stream = new PassThrough();
  const chunks: Buffer[] = [];
  stream.on('data', (chunk: Buffer) => chunks.push(chunk));
  return { stream, text: () => Buffer.concat(chunks).toString('utf8') };
}

describe('scopeOf', () => {
  it('reads the paths of the scope a job carries, and no scope when it carries none', () => {
    expect([scopeOf({ paths: ['src', 2] }), scopeOf(undefined)]).toEqual([
      { paths: ['src', '2'] },
      undefined,
    ]);
  });
});

describe('project job loop', () => {
  it('marks each job on every stream and records a job that failed', async () => {
    const stdout = collector();
    const stderr = collector();

    const progress = await workedOn(['\n', jobLine('failing')], {
      stdout: stdout.stream,
      stderr: stderr.stream,
    });

    const marked = `${JOB_START_MARKER}${JOB_END_MARKER}`;
    expect([progress, stdout.text(), stderr.text()]).toEqual([marked, marked, marked]);
    const result: unknown = JSON.parse(readFileSync(path.join(root, 'failing.json'), 'utf8'));
    expect([typeof fieldOf(result, 'error'), fieldOf(result, 'retire')]).toEqual(['string', false]);
  });

  it('works in the current folder and retires a worker that holds too much memory', async () => {
    const rss = vi.spyOn(process.memoryUsage, 'rss').mockReturnValue(2 * 1024 * 1024 * 1024);
    try {
      await workedOn([currentFolderJobLine('retiring')], {
        stdout: new PassThrough(),
        stderr: new PassThrough(),
      });
    } finally {
      rss.mockRestore();
    }

    const result: unknown = JSON.parse(readFileSync(path.join(root, 'retiring.json'), 'utf8'));
    expect(fieldOf(result, 'retire')).toBe(true);
  });

  it('reads jobs from the worker input and reports progress on descriptor 3', () => {
    const stdin = new PassThrough();
    const stdout = new PassThrough();
    const stderr = new PassThrough();

    const env = { PROBE: 'set' };

    expect(workerStreamsOf({ env, stdin, stdout, stderr })).toEqual({
      environment: env,
      input: stdin,
      stdout,
      stderr,
      progressDescriptor: 3,
    });
  });

  it('stops when a job stream refuses the job marker', async () => {
    const stdout = new Writable({
      write: (_chunk, _encoding, callback) => {
        callback(new Error('stream closed'));
      },
    });
    stdout.on('error', () => undefined);

    await expect(
      workedOn([jobLine('refused')], { stdout, stderr: new PassThrough() }),
    ).rejects.toThrow('stream closed');
  });
});
