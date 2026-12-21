import { writeSync } from 'node:fs';
import { writeFile } from 'node:fs/promises';
import { createInterface } from 'node:readline';
import { runProjectOf } from './cli.mts';
import { withCliDefaults } from './cli-defaults.mts';
import { PROGRESS_DESCRIPTOR, type ProjectJob } from './projects/run/execution/launch.mts';
import { JOB_END_MARKER, JOB_START_MARKER } from './projects/run/execution/workers/job-streams.mts';
import type { CliInput } from './cli-context.mts';
import type { Scope } from './scope/scope-findings.mts';
import { fieldOf, textsOf } from '../shared/values/readers.mts';
import { withInternalFrames } from '../shared/messages/crashes/internal-error.mts';
import { enterProcessTask } from '../shared/processes/process-log/process-log.mts';
import { sharedMemoryOf } from '../shared/processes/memory/memory-lease.mts';
import { resolveMaxParallel } from '../shared/processes/machine-capacity.mts';
import {
  type Keeping,
  endIdleHosts,
  keepIdleHosts,
  endJob as endHostsJob,
  startJob as startHostsJob,
} from './diff/execution/processes/idle-hosts.mts';
import { typescriptRuntime } from './languages/typescript-runtime.mts';

function scopeOf(value: unknown): Scope | undefined {
  return value === undefined ? undefined : { paths: textsOf(fieldOf(value, 'paths')) };
}

type JobResult = { readonly exitCode: number } | { readonly error: string };

const RETIRE_ABOVE_RSS_BYTES = 1536 * 1024 * 1024;
const IDLE_HOSTS_LINGER_MS = 5_000;

const jobOf: (input: string) => ProjectJob = JSON.parse;

function progressOf(descriptor: number): CliInput['progress'] {
  const progress = {
    fd: descriptor,
    write: (line: string): number => writeSync(descriptor, line),
  };
  return progress;
}

async function settle(
  job: ProjectJob,
  streams: JobStreams,
  injected: CliInput,
): Promise<JobResult> {
  try {
    const progress = progressOf(streams.progressDescriptor);
    const defaults = withCliDefaults({ ...job.input, ...injected, progress }, process);
    const cli = {
      ...defaults,
      indexFile: job.indexFile,
      scope: scopeOf(job.scope),
      options: job.options,
    };
    Object.assign(
      cli.environment,
      typescriptRuntime.redirectToBundledTypeScriptApi(cli.environment),
    );
    const exitCode = await runProjectOf(cli)(job.options, job.extraCli);
    return { exitCode };
  } catch (error) {
    return {
      error: withInternalFrames(error instanceof Error ? error.message : String(error), error),
    };
  }
}

export type JobStreams = {
  readonly environment?: NodeJS.ProcessEnv;
  readonly input: NodeJS.ReadableStream;
  readonly stdout: NodeJS.WritableStream;
  readonly stderr: NodeJS.WritableStream;
  readonly progressDescriptor: number;
};

export function workerStreamsOf(worker: {
  readonly env: NodeJS.ProcessEnv;
  readonly stdin: NodeJS.ReadableStream;
  readonly stdout: NodeJS.WritableStream;
  readonly stderr: NodeJS.WritableStream;
}): JobStreams {
  return {
    environment: worker.env,
    input: worker.stdin,
    stdout: worker.stdout,
    stderr: worker.stderr,
    progressDescriptor: PROGRESS_DESCRIPTOR,
  };
}

function written(stream: NodeJS.WritableStream, text: string): Promise<void> {
  return new Promise((resolve, reject) => {
    stream.write(text, (error) => {
      if (error) {
        reject(error);
        return;
      }
      resolve();
    });
  });
}

function markProgress(descriptor: number, marker: string): void {
  writeSync(descriptor, marker);
}

async function markJob(streams: JobStreams, marker: string): Promise<void> {
  await written(streams.stdout, marker);
  await written(streams.stderr, marker);
  markProgress(streams.progressDescriptor, marker);
}

type Worker = { readonly injected: CliInput; readonly memory: Keeping['memory'] };

async function settledWithHosts(
  job: ProjectJob,
  streams: JobStreams,
  { injected, memory }: Worker,
): Promise<JobResult> {
  keepIdleHosts({
    maxIdle: resolveMaxParallel(job.input.environment),
    lingerMs: IDLE_HOSTS_LINGER_MS,
    memory,
  });
  startHostsJob();
  try {
    return await settle(job, streams, injected);
  } finally {
    endHostsJob();
  }
}

async function workOn(job: ProjectJob, streams: JobStreams, worker: Worker): Promise<void> {
  enterProcessTask(job.input.environment, job.input.workingDirectory ?? process.cwd());
  await markJob(streams, JOB_START_MARKER);
  const result = await settledWithHosts(job, streams, worker);
  const retire = process.memoryUsage.rss() > RETIRE_ABOVE_RSS_BYTES;
  if (retire) {
    endIdleHosts();
  }
  await writeFile(job.resultFile, JSON.stringify({ ...result, retire }));
  process.exitCode = undefined;
  await markJob(streams, JOB_END_MARKER);
}

export async function workOnJobs(streams: JobStreams, injected: CliInput): Promise<void> {
  const worker: Worker = { injected, memory: sharedMemoryOf(streams.environment ?? {}) };
  try {
    for await (const line of createInterface({ input: streams.input, crlfDelay: Infinity })) {
      if (line.trim() !== '') {
        await workOn(jobOf(line), streams, worker);
      }
    }
  } finally {
    endIdleHosts();
  }
}
