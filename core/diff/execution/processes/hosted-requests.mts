import { writeSync } from 'node:fs';
import { type FileHandle, open } from 'node:fs/promises';
import { createInterface } from 'node:readline';
import { pathToFileURL } from 'node:url';
import { fieldOf, fieldsOf, textOf, textsOf } from '../../../../shared/values/readers.mts';
import { enterProcessTask } from '../../../../shared/processes/process-log/process-log.mts';

type HostedRequest = {
  readonly script: string;
  readonly args: readonly string[];
  readonly cwd: string;
  readonly env: Readonly<Record<string, string>>;
  readonly stdoutFile: string;
  readonly stderrFile: string;
};

type TextSink = { readonly write: (text: string) => unknown };

type TaskSinks = { readonly stdout: TextSink; readonly stderr: TextSink };

type HostedRun = (
  args: readonly string[],
  output: TaskSinks,
  environment: NodeJS.ProcessEnv,
) => Promise<number>;

type TaskOutput = {
  readonly files: FileHandle[];
  readonly restores: (() => void)[];
};

type HostProcess = Pick<NodeJS.Process, 'env' | 'stdout' | 'stderr' | 'chdir' | 'exitCode'>;

export type AnalyzerHost = {
  readonly process: HostProcess;
  readonly statusDescriptor: number;
  readonly stderrDescriptor: number;
  /** Above this resident size the host answers its task, asks not to be given more and stops. */
  readonly retireResidentBytes?: number;
  /** Adds the host's resident size in mebibytes to each status line, for the pool that keeps it idle. */
  readonly reportResident: boolean;
};

const HOSTED_RUN_EXPORT = 'hostedRun';
const WRITE_METHOD = 'write';

function requestOf(line: string): HostedRequest {
  const value: unknown = JSON.parse(line);
  const env: Record<string, string> = {};
  for (const [name, setting] of Object.entries(fieldsOf(fieldOf(value, 'env')))) {
    if (typeof setting === 'string') {
      env[name] = setting;
    }
  }
  return {
    script: textOf(fieldOf(value, 'script')),
    args: textsOf(fieldOf(value, 'args')),
    cwd: textOf(fieldOf(value, 'cwd')),
    env,
    stdoutFile: textOf(fieldOf(value, 'stdoutFile')),
    stderrFile: textOf(fieldOf(value, 'stderrFile')),
  };
}

function replaceEnvironment(
  current: NodeJS.ProcessEnv,
  environment: Readonly<Record<string, string>>,
): void {
  for (const name of Object.keys(current)) {
    if (!(name in environment)) {
      Reflect.deleteProperty(current, name);
    }
  }
  Object.assign(current, environment);
}

function chunkBytes(chunk: unknown): Uint8Array {
  return chunk instanceof Uint8Array ? chunk : Buffer.from(String(chunk));
}

function redirected(stream: NodeJS.WriteStream, descriptor: number): () => void {
  const original = Reflect.get(stream, WRITE_METHOD);
  Reflect.set(stream, WRITE_METHOD, (chunk: unknown, ...rest: unknown[]) => {
    writeSync(descriptor, chunkBytes(chunk));
    const callback = rest.find((item) => typeof item === 'function');
    if (typeof callback === 'function') {
      Reflect.apply(callback, undefined, []);
    }
    return true;
  });
  return () => {
    Reflect.set(stream, WRITE_METHOD, original);
  };
}

function sinkOf(descriptor: number): TextSink {
  return {
    write(text: string): boolean {
      writeSync(descriptor, text);
      return true;
    },
  };
}

function reportFailure(descriptor: number, error: unknown): void {
  const text = error instanceof Error ? (error.stack ?? error.message) : String(error);
  writeSync(descriptor, `${text}\n`);
}

const RETIRE_RESIDENT_BYTES = 1.5 * 1024 * 1024 * 1024;

const MEBIBYTE = 1024 * 1024;

type Reply = {
  readonly status: number;
  readonly resident: number | undefined;
  readonly retire: boolean;
};

function writeStatus(descriptor: number, { status, resident, retire }: Reply): void {
  const megabytes = resident === undefined ? {} : { megabytes: Math.ceil(resident / MEBIBYTE) };
  const line = { status, ...megabytes, ...(retire ? { retire } : {}) };
  writeSync(descriptor, `${JSON.stringify(line)}\n`);
}

async function hostedRunOf(script: string): Promise<HostedRun> {
  const runner: unknown = await import(pathToFileURL(script).href);
  const run: unknown = fieldOf(runner, HOSTED_RUN_EXPORT);
  if (typeof run !== 'function') {
    throw new TypeError(`${script} does not export ${HOSTED_RUN_EXPORT}`);
  }
  return async (args, output, environment) =>
    Number(await Reflect.apply(run, undefined, [args, output, environment]));
}

async function openTaskOutput(
  request: HostedRequest,
  output: TaskOutput,
  host: HostProcess,
): Promise<TaskSinks> {
  const stdout = await open(request.stdoutFile, 'a');
  output.files.push(stdout);
  const stderr = await open(request.stderrFile, 'a');
  output.files.push(stderr);
  output.restores.push(redirected(host.stdout, stdout.fd), redirected(host.stderr, stderr.fd));
  return { stdout: sinkOf(stdout.fd), stderr: sinkOf(stderr.fd) };
}

async function closeTaskOutput({ files, restores }: TaskOutput, host: HostProcess): Promise<void> {
  for (const restore of restores) {
    restore();
  }
  await Promise.all(files.map((file) => file.close()));
  host.exitCode = undefined;
}

async function runRequest(request: HostedRequest, host: AnalyzerHost): Promise<number> {
  const output: TaskOutput = { files: [], restores: [] };
  try {
    replaceEnvironment(host.process.env, request.env);
    host.process.chdir(request.cwd);
    const sinks = await openTaskOutput(request, output, host.process);
    const run = await hostedRunOf(request.script);
    return await run(request.args, sinks, host.process.env);
  } catch (error) {
    reportFailure(output.files[1]?.fd ?? host.stderrDescriptor, error);
    return 1;
  } finally {
    await closeTaskOutput(output, host.process);
  }
}

export async function serveRequests(
  input: NodeJS.ReadableStream,
  host: AnalyzerHost,
): Promise<void> {
  for await (const line of createInterface({ input })) {
    if (line.trim() === '') {
      continue;
    }
    const request = requestOf(line);
    enterProcessTask(request.env, request.cwd);
    const status = await runRequest(request, host);
    const resident = process.memoryUsage.rss();
    const retire = resident > (host.retireResidentBytes ?? RETIRE_RESIDENT_BYTES);
    writeStatus(host.statusDescriptor, {
      status,
      resident: host.reportResident ? resident : undefined,
      retire,
    });
    if (retire) {
      return;
    }
  }
}
