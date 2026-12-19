import { realpathSync } from 'node:fs';
import { createInterface } from 'node:readline';
import type { Readable, Writable } from 'node:stream';
import {
  fieldOf,
  isPlainObject,
  messageOf,
  optionalText,
  textsOf,
  parseJson,
  textOf,
} from '../../../../../shared/values/readers.mts';
import { attempt } from '../../../../../shared/values/attempt/attempt.mts';
import {
  type CallEnvironment,
  type EnvironmentChange,
  type StderrStream,
  withEnvironment,
  withStderr,
} from './call-scope.mts';
import { doneMarker } from './call-protocol.mts';

export type CallRequest = EnvironmentChange & {
  readonly id: string;
  readonly url: string;
  readonly name: string;
  readonly arguments: readonly unknown[];
  readonly stderr?: string;
};
export type CallHost = {
  readonly env: NodeJS.ProcessEnv;
  readonly stderr: StderrStream;
};
export type CallReply = {
  readonly status: number;
  readonly value?: unknown;
  readonly message?: string;
  readonly stderr: string;
};

function environmentOf(value: unknown): CallEnvironment {
  if (!isPlainObject(value)) {
    return {};
  }
  return Object.fromEntries(
    Object.entries(value).filter(
      (entry): entry is [string, string] => typeof entry[1] === 'string',
    ),
  );
}

function removedNames(value: unknown): string[] {
  if (!isPlainObject(value)) {
    return [];
  }
  return Object.entries(value)
    .filter((entry) => typeof entry[1] !== 'string')
    .map(([name]) => name);
}

export function requestOf(line: string): CallRequest {
  const value = parseJson(line);
  const listed = fieldOf(value, 'arguments');
  const stderr = optionalText(fieldOf(value, 'stderr'));
  return {
    id: textOf(fieldOf(value, 'id')),
    url: textOf(fieldOf(value, 'url')),
    name: textOf(fieldOf(value, 'name')),
    arguments: Array.isArray(listed) ? listed : [],
    environment: environmentOf(fieldOf(value, 'environment')),
    unset: [...textsOf(fieldOf(value, 'unset')), ...removedNames(fieldOf(value, 'environment'))],
    replaceEnvironment: fieldOf(value, 'replaceEnvironment') === true,
    ...(stderr === undefined ? {} : { stderr }),
  };
}

function exitStatus(): number {
  const code = process.exitCode;
  process.exitCode = undefined;
  const status = Number(code ?? 0);
  return Number.isInteger(status) ? status : 1;
}

async function invoke(request: CallRequest): Promise<unknown> {
  const loaded: unknown = await import(request.url);
  const target = fieldOf(loaded, request.name);
  if (typeof target !== 'function') {
    throw new TypeError(`${request.url} has no function ${request.name}`);
  }
  const value: unknown = await Reflect.apply(target, undefined, [...request.arguments]);
  return value;
}

function failure(error: unknown, host: CallHost): CallReply {
  const message = messageOf(error);
  host.stderr.write(`${error instanceof Error ? (error.stack ?? message) : message}\n`);
  return { status: 1, message, stderr: '' };
}

export async function runCall(request: CallRequest, host: CallHost): Promise<CallReply> {
  const directory = process.cwd();
  const restoreEnvironment = withEnvironment(host.env, request);
  process.exitCode = undefined;
  const stderr = attempt(() => withStderr(host.stderr, request.stderr));
  if (!stderr.ok) {
    restoreEnvironment();
    return { ...failure(stderr.error, host), message: messageOf(stderr.error) };
  }
  try {
    const value = await invoke(request);
    return { status: exitStatus(), value, stderr: stderr.value.text() };
  } catch (error) {
    exitStatus();
    return { ...failure(error, host), stderr: stderr.value.text() };
  } finally {
    stderr.value.restore();
    restoreEnvironment();
    process.chdir(directory);
  }
}

function idOf(line: string): string {
  const value = attempt(() => parseJson(line));
  return value.ok ? (optionalText(fieldOf(value.value, 'id')) ?? '') : '';
}

function replyLine(id: string, reply: CallReply): string {
  const encoded = attempt(() => JSON.stringify(reply));
  const text = encoded.ok
    ? encoded.value
    : JSON.stringify({
        status: 1,
        message: `the reply cannot be sent: ${messageOf(encoded.error)}`,
        stderr: reply.stderr,
      });
  return `${doneMarker(id)}${text}\n`;
}

function written(output: Writable, text: string): Promise<void> {
  return new Promise((resolve, reject) => {
    output.write(text, (error) => {
      if (error === null || error === undefined) {
        resolve();
      } else {
        reject(error);
      }
    });
  });
}

export async function serveCalls(input: Readable, output: Writable, host: CallHost): Promise<void> {
  process.on('unhandledRejection', (reason) => {
    host.stderr.write(`a call left a rejected promise: ${messageOf(reason)}\n`);
  });
  for await (const line of createInterface({ input, crlfDelay: Infinity })) {
    if (line.trim() === '') {
      continue;
    }
    const request = attempt(() => requestOf(line));
    const id = request.ok ? request.value.id : idOf(line);
    const reply = request.ok
      ? await runCall(request.value, host)
      : { status: 1, message: messageOf(request.error), stderr: '' };
    await written(output, replyLine(id, reply));
  }
}

async function serveUntilClosed(input: Readable, output: Writable, host: CallHost): Promise<void> {
  try {
    await serveCalls(input, output, host);
  } catch (error) {
    host.stderr.write(`the call server stopped: ${messageOf(error)}\n`);
    process.exitCode = 1;
  }
}

if (process.argv[1] !== undefined && realpathSync(process.argv[1]) === import.meta.filename) {
  void serveUntilClosed(process.stdin, process.stdout, process);
}
