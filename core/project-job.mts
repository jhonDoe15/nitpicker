import { writeSync } from 'node:fs';
import { writeFile } from 'node:fs/promises';
import { createInterface } from 'node:readline';
import { runProjectOf } from './cli.mts';
import { withCliDefaults } from './cli-defaults.mts';
import { redirectToBundledTypeScriptApi } from '../languages/typescript/typescript-api/api-selection.mts';
import { PROGRESS_DESCRIPTOR, type ProjectJob } from './projects/run/execution/launch.mts';
import { JOB_END_MARKER, JOB_START_MARKER } from './projects/run/execution/workers/job-streams.mts';
import type { CliInput } from './cli-context.mts';
import type { Scope } from './scope/scope-findings.mts';
import { fieldOf, textsOf } from '../shared/values/readers.mts';
import { withInternalFrames } from '../shared/messages/crashes/internal-error.mts';

function scopeOf(value: unknown): Scope | undefined {
  return value === undefined ? undefined : { paths: textsOf(fieldOf(value, 'paths')) };
}

type JobResult = { readonly exitCode: number } | { readonly error: string };

const RETIRE_ABOVE_RSS_BYTES = 1536 * 1024 * 1024;

const jobOf: (input: string) => ProjectJob = JSON.parse;

const progress = {
  fd: PROGRESS_DESCRIPTOR,
  write: (line: string): number => writeSync(PROGRESS_DESCRIPTOR, line),
};

async function settle(job: ProjectJob, injected: CliInput): Promise<JobResult> {
  try {
    const defaults = withCliDefaults({ ...job.input, ...injected, progress }, process);
    const cli = {
      ...defaults,
      indexFile: job.indexFile,
      scope: scopeOf(job.scope),
      options: job.options,
    };
    Object.assign(cli.environment, redirectToBundledTypeScriptApi(cli.environment));
    const exitCode = await runProjectOf(cli)(job.options, job.extraCli);
    return { exitCode };
  } catch (error) {
    return {
      error: withInternalFrames(error instanceof Error ? error.message : String(error), error),
    };
  }
}

export type JobStreams = {
  readonly input: NodeJS.ReadableStream;
  readonly stdout: NodeJS.WritableStream;
  readonly stderr: NodeJS.WritableStream;
};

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

function markProgress(marker: string): void {
  writeSync(PROGRESS_DESCRIPTOR, marker);
}

async function markJob(streams: JobStreams, marker: string): Promise<void> {
  await written(streams.stdout, marker);
  await written(streams.stderr, marker);
  markProgress(marker);
}

export async function workOnJobs(streams: JobStreams, injected: CliInput = {}): Promise<void> {
  for await (const line of createInterface({ input: streams.input, crlfDelay: Infinity })) {
    if (line.trim() === '') {
      continue;
    }
    const job = jobOf(line);
    await markJob(streams, JOB_START_MARKER);
    const result = await settle(job, injected);
    const retire = process.memoryUsage.rss() > RETIRE_ABOVE_RSS_BYTES;
    await writeFile(job.resultFile, JSON.stringify({ ...result, retire }));
    process.exitCode = undefined;
    await markJob(streams, JOB_END_MARKER);
  }
}
