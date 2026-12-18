import { closeSync, openSync, writeSync } from 'node:fs';

export type CallEnvironment = Readonly<Record<string, string | null>>;
type StderrWrite = typeof process.stderr.write;
export type StderrScope = { readonly text: () => string; readonly restore: () => void };

export function withEnvironment(environment: CallEnvironment, replace = false): () => void {
  const saved = { ...process.env };
  if (replace) {
    for (const name of Object.keys(process.env)) {
      if (!(name in environment)) {
        Reflect.deleteProperty(process.env, name);
      }
    }
  }
  for (const [name, value] of Object.entries(environment)) {
    if (value === null) {
      Reflect.deleteProperty(process.env, name);
    } else {
      process.env[name] = value;
    }
  }
  return () => {
    for (const name of Object.keys(process.env)) {
      if (!(name in saved)) {
        Reflect.deleteProperty(process.env, name);
      }
    }
    Object.assign(process.env, saved);
  };
}

function chunkText(chunk: unknown): string {
  if (typeof chunk === 'string') {
    return chunk;
  }
  return chunk instanceof Uint8Array ? Buffer.from(chunk).toString('utf8') : String(chunk);
}

function callbackOf(values: readonly unknown[]): (() => void) | undefined {
  const last = values.at(-1);
  return typeof last === 'function' ? () => Reflect.apply(last, undefined, []) : undefined;
}

export function withStderr(file: string | undefined): StderrScope {
  const original: StderrWrite = process.stderr.write;
  const descriptor = file === undefined ? undefined : openSync(file, 'w');
  const kept: string[] = [];
  const write = (chunk: unknown, ...rest: unknown[]): boolean => {
    const text = chunkText(chunk);
    if (descriptor === undefined) {
      kept.push(text);
    } else {
      writeSync(descriptor, text);
    }
    const done = callbackOf(rest);
    if (done !== undefined) {
      queueMicrotask(done);
    }
    return true;
  };
  Object.defineProperty(process.stderr, 'write', {
    value: write,
    configurable: true,
    writable: true,
  });
  return {
    text: () => kept.join(''),
    restore() {
      Object.defineProperty(process.stderr, 'write', {
        value: original,
        configurable: true,
        writable: true,
      });
      if (descriptor !== undefined) {
        closeSync(descriptor);
      }
    },
  };
}
