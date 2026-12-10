import { writeSync } from 'node:fs';
import { type FileHandle, open } from 'node:fs/promises';
import { createInterface } from 'node:readline';
import { pathToFileURL } from 'node:url';
import { fieldOf, fieldsOf, textOf, textsOf } from '../../../../shared/values/readers.mts';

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

const STATUS_DESCRIPTOR = 3;
const HOST_STDERR_DESCRIPTOR = 2;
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

function replaceEnvironment(environment: Readonly<Record<string, string>>): void {
  for (const name of Object.keys(process.env)) {
    if (!(name in environment)) {
      Reflect.deleteProperty(process.env, name);
    }
  }
  Object.assign(process.env, environment);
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

function writeStatus(status: number): void {
  writeSync(STATUS_DESCRIPTOR, `${JSON.stringify({ status })}\n`);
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

async function openTaskOutput(request: HostedRequest, output: TaskOutput): Promise<TaskSinks> {
  const stdout = await open(request.stdoutFile, 'a');
  output.files.push(stdout);
  const stderr = await open(request.stderrFile, 'a');
  output.files.push(stderr);
  output.restores.push(
    redirected(process.stdout, stdout.fd),
    redirected(process.stderr, stderr.fd),
  );
  return { stdout: sinkOf(stdout.fd), stderr: sinkOf(stderr.fd) };
}

async function closeTaskOutput({ files, restores }: TaskOutput): Promise<void> {
  for (const restore of restores) {
    restore();
  }
  await Promise.all(files.map((file) => file.close()));
  process.exitCode = undefined;
}

async function runRequest(request: HostedRequest): Promise<number> {
  const output: TaskOutput = { files: [], restores: [] };
  try {
    replaceEnvironment(request.env);
    process.chdir(request.cwd);
    const sinks = await openTaskOutput(request, output);
    const run = await hostedRunOf(request.script);
    return await run(request.args, sinks, process.env);
  } catch (error) {
    reportFailure(output.files[1]?.fd ?? HOST_STDERR_DESCRIPTOR, error);
    return 1;
  } finally {
    await closeTaskOutput(output);
  }
}

export async function serveRequests(input: NodeJS.ReadableStream): Promise<void> {
  for await (const line of createInterface({ input })) {
    if (line.trim() !== '') {
      writeStatus(await runRequest(requestOf(line)));
    }
  }
}

const invokedPath = process.argv[1];

if (invokedPath !== undefined && import.meta.url === pathToFileURL(invokedPath).href) {
  await serveRequests(process.stdin);
  process.exit(0);
}
