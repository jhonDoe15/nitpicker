import { realpathSync } from 'node:fs';
import { createInterface } from 'node:readline';
import type { Readable, Writable } from 'node:stream';
import {
  fieldOf,
  isPlainObject,
  messageOf,
  optionalText,
  parseJson,
  textOf,
} from '../../../../../shared/values/readers.mts';
import { attempt } from '../../../../../shared/values/attempt/attempt.mts';
import { type CallEnvironment, withEnvironment, withStderr } from './call-scope.mts';
import { doneMarker } from './call-protocol.mts';

export type CallRequest = {
  readonly id: string;
  readonly url: string;
  readonly name: string;
  readonly arguments: readonly unknown[];
  readonly environment: CallEnvironment;
  readonly replaceEnvironment?: boolean;
  readonly stderr?: string;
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
    Object.entries(value).map(([name, entry]) => [name, typeof entry === 'string' ? entry : null]),
  );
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

function failure(error: unknown): CallReply {
  const message = messageOf(error);
  process.stderr.write(`${error instanceof Error ? (error.stack ?? message) : message}\n`);
  return { status: 1, message, stderr: '' };
}

export async function runCall(request: CallRequest): Promise<CallReply> {
  const directory = process.cwd();
  const restoreEnvironment = withEnvironment(
    request.environment,
    request.replaceEnvironment === true,
  );
  process.exitCode = undefined;
  const stderr = attempt(() => withStderr(request.stderr));
  if (!stderr.ok) {
    restoreEnvironment();
    return { ...failure(stderr.error), message: messageOf(stderr.error) };
  }
  try {
    const value = await invoke(request);
    return { status: exitStatus(), value, stderr: stderr.value.text() };
  } catch (error) {
    exitStatus();
    return { ...failure(error), stderr: stderr.value.text() };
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

export async function serveCalls(input: Readable, output: Writable): Promise<void> {
  process.on('unhandledRejection', (reason) => {
    process.stderr.write(`a call left a rejected promise: ${messageOf(reason)}\n`);
  });
  for await (const line of createInterface({ input, crlfDelay: Infinity })) {
    if (line.trim() === '') {
      continue;
    }
    const request = attempt(() => requestOf(line));
    const id = request.ok ? request.value.id : idOf(line);
    const reply = request.ok
      ? await runCall(request.value)
      : { status: 1, message: messageOf(request.error), stderr: '' };
    await written(output, replyLine(id, reply));
  }
}

if (process.argv[1] !== undefined && realpathSync(process.argv[1]) === import.meta.filename) {
  void serveCalls(process.stdin, process.stdout);
}
