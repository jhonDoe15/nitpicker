import { type ChildProcessByStdio, spawn } from 'node:child_process';
import { once } from 'node:events';
import type { Readable, Writable } from 'node:stream';
import type { TextOutput } from '../../../../cli-context.mts';
import {
  type Finished,
  type Labelled,
  labelledLines,
  PROGRESS_DESCRIPTOR,
  PROJECT_RUN_TIMEOUT_MS,
  readResult,
  type Settled,
  settledOf,
} from '../launch.mts';
import { type JobStream, jobStream } from './job-streams.mts';
import { fieldOf } from '../../../../../shared/values/readers.mts';

export type WorkerPoolOptions = {
  readonly workerScript: string;
  readonly environment: NodeJS.ProcessEnv;
  readonly progress: TextOutput;
};

type PoolLaunch = {
  readonly label: string;
  readonly job: { readonly resultFile: string };
};

export type WorkerPool = {
  readonly run: (launch: PoolLaunch) => Promise<Finished>;
  readonly close: () => Promise<void>;
  /** Ends the running jobs and refuses further ones. */
  readonly stop: () => void;
};

const PROGRESS_STREAM = 'progress';

type StreamName = 'stdout' | 'stderr' | typeof PROGRESS_STREAM;

type ActiveJob = {
  readonly resultFile: string;
  readonly stdout: Buffer[];
  readonly stderr: Buffer[];
  readonly lines: Labelled;
  readonly ended: Set<StreamName>;
  readonly timer: NodeJS.Timeout;
  readonly resolve: (finished: Finished) => void;
};

type Child = ChildProcessByStdio<Writable, Readable, Readable>;

type Worker = {
  readonly child: Child;
  readonly streams: Readonly<Record<StreamName, JobStream>>;
  readonly stopTimers: NodeJS.Timeout[];
  active: ActiveJob | undefined;
  alive: boolean;
  closed: boolean;
};

type Stopping = { readonly terminateAfterMs: number; readonly killAfterMs: number };

const STREAM_NAMES: readonly StreamName[] = ['stdout', 'stderr', PROGRESS_STREAM];
const STOP_GRACE_MS = 5000;
const GRACEFUL_STOP: Stopping = { terminateAfterMs: STOP_GRACE_MS, killAfterMs: 2 * STOP_GRACE_MS };
const TIMED_OUT_STOP: Stopping = { terminateAfterMs: 0, killAfterMs: STOP_GRACE_MS };

function discard(): void {
  return undefined;
}

function signalAfter(worker: Worker, signal: NodeJS.Signals, delayMs: number): void {
  const timer = setTimeout(() => {
    worker.child.kill(signal);
  }, delayMs);
  worker.stopTimers.push(timer.unref());
}

function stopWorker(worker: Worker, { terminateAfterMs, killAfterMs }: Stopping): void {
  worker.child.stdin.end();
  signalAfter(worker, 'SIGTERM', terminateAfterMs);
  signalAfter(worker, 'SIGKILL', killAfterMs);
}

function asksToRetire(resultFile: string): boolean {
  const read = readResult(resultFile);
  return 'result' in read && fieldOf(read.result, 'retire') === true;
}

function activeOf(worker: Worker): readonly ActiveJob[] {
  return worker.active === undefined ? [] : [worker.active];
}

function finishJob(worker: Worker, job: ActiveJob, settled: Settled): void {
  worker.active = undefined;
  clearTimeout(job.timer);
  for (const name of STREAM_NAMES) {
    worker.streams[name].flush(discard);
  }
  job.lines.flush();
  job.resolve({
    stdout: Buffer.concat(job.stdout).toString('utf8'),
    stderr: Buffer.concat(job.stderr).toString('utf8'),
    ...settled,
  });
}

function keeper(job: ActiveJob, name: StreamName): (output: Buffer) => void {
  return (output) => {
    if (name === PROGRESS_STREAM) {
      job.lines.write(output);
      return;
    }
    job[name].push(output);
  };
}

function onStream(worker: Worker, name: StreamName, chunk: Buffer): void {
  const job = worker.active;
  if (job === undefined || job.ended.has(name)) {
    worker.streams[name].push(chunk, discard);
    return;
  }
  if (!worker.streams[name].push(chunk, keeper(job, name))) {
    return;
  }
  job.ended.add(name);
  if (job.ended.size === STREAM_NAMES.length) {
    finishJob(worker, job, settledOf(job.resultFile, 'the end of the job'));
  }
}

function onClose(worker: Worker, ending: string): void {
  worker.alive = false;
  worker.closed = true;
  for (const timer of worker.stopTimers) {
    clearTimeout(timer);
  }
  for (const job of activeOf(worker)) {
    for (const name of STREAM_NAMES) {
      worker.streams[name].flush(keeper(job, name));
    }
    finishJob(worker, job, settledOf(job.resultFile, ending));
  }
}

function startWorker(options: WorkerPoolOptions, closed: (worker: Worker) => void): Worker {
  const child: Child = spawn(process.execPath, [options.workerScript], {
    stdio: ['pipe', 'pipe', 'pipe', 'pipe'],
    env: options.environment,
  });
  const worker: Worker = {
    child,
    streams: { stdout: jobStream(), stderr: jobStream(), progress: jobStream() },
    stopTimers: [],
    active: undefined,
    alive: true,
    closed: false,
  };
  child.on('close', (code, signal) => {
    onClose(worker, signal ?? `exit ${String(code)}`);
    closed(worker);
  });
  child.on('exit', () => {
    worker.alive = false;
  });
  child.on('error', (error) => {
    worker.alive = false;
    for (const job of activeOf(worker)) {
      finishJob(worker, job, { exitCode: 2, error: error.message });
    }
  });
  child.stdin.on('error', discard);
  child.stdout.on('data', (chunk: Buffer) => {
    onStream(worker, 'stdout', chunk);
  });
  child.stderr.on('data', (chunk: Buffer) => {
    onStream(worker, 'stderr', chunk);
  });
  child.stdio[PROGRESS_DESCRIPTOR]?.on('data', (chunk: Buffer) => {
    onStream(worker, PROGRESS_STREAM, chunk);
  });
  return worker;
}

function runOn(
  worker: Worker,
  { label, job }: PoolLaunch,
  progress: TextOutput,
): Promise<Finished> {
  return new Promise((resolve) => {
    worker.active = {
      resultFile: job.resultFile,
      stdout: [],
      stderr: [],
      lines: labelledLines(label, progress),
      ended: new Set(),
      timer: setTimeout(() => {
        stopWorker(worker, TIMED_OUT_STOP);
      }, PROJECT_RUN_TIMEOUT_MS),
      resolve,
    };
    worker.child.stdin.write(`${JSON.stringify(job)}\n`);
  });
}

export function startWorkerPool(options: WorkerPoolOptions): WorkerPool {
  const idle: Worker[] = [];
  const started = new Set<Worker>();
  const state = { stopped: false };
  function take(): Worker {
    for (const worker of idle.splice(0)) {
      if (worker.alive) {
        idle.push(worker);
      }
    }
    const reused = idle.pop();
    if (reused !== undefined) {
      return reused;
    }
    const created = startWorker(options, (worker) => started.delete(worker));
    started.add(created);
    return created;
  }
  return {
    async run(launch) {
      if (state.stopped) {
        return { exitCode: 2, stdout: '', stderr: '', error: 'the run was stopped' };
      }
      const worker = take();
      const finished = await runOn(worker, launch, options.progress);
      if (worker.alive && asksToRetire(launch.job.resultFile)) {
        stopWorker(worker, GRACEFUL_STOP);
      } else if (worker.alive) {
        idle.push(worker);
      }
      return finished;
    },
    async close() {
      const running = [...started].filter((worker) => !worker.closed);
      const closing = running.map((worker) => once(worker.child, 'close'));
      for (const worker of running) {
        stopWorker(worker, GRACEFUL_STOP);
      }
      await Promise.all(closing);
    },
    stop() {
      state.stopped = true;
      for (const worker of started) {
        if (!worker.closed) {
          stopWorker(worker, TIMED_OUT_STOP);
        }
      }
    },
  };
}
