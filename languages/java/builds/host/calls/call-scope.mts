import { closeSync, openSync, writeSync } from 'node:fs';

export type CallEnvironment = Readonly<Record<string, string>>;
export type EnvironmentChange = {
  readonly environment: CallEnvironment;
  readonly unset: readonly string[];
  readonly replaceEnvironment: boolean;
};
const WRITE = 'write';

export type StderrStream = Pick<NodeJS.WriteStream, typeof WRITE>;
export type StderrScope = { readonly text: () => string; readonly restore: () => void };

function removeAll(target: NodeJS.ProcessEnv, names: Iterable<string>): void {
  for (const name of names) {
    Reflect.deleteProperty(target, name);
  }
}

export function withEnvironment(target: NodeJS.ProcessEnv, change: EnvironmentChange): () => void {
  const saved = { ...target };
  if (change.replaceEnvironment) {
    removeAll(
      target,
      Object.keys(target).filter((name) => !(name in change.environment)),
    );
  }
  removeAll(target, change.unset);
  Object.assign(target, change.environment);
  return () => {
    removeAll(
      target,
      Object.keys(target).filter((name) => !(name in saved)),
    );
    Object.assign(target, saved);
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
  if (typeof last !== 'function') {
    return undefined;
  }
  return () => {
    Reflect.apply(last, undefined, []);
  };
}

function replaceWrite(stream: StderrStream, descriptor: PropertyDescriptor | undefined): void {
  if (descriptor === undefined) {
    Reflect.deleteProperty(stream, WRITE);
    return;
  }
  Object.defineProperty(stream, WRITE, descriptor);
}

export function withStderr(stream: StderrStream, file: string | undefined): StderrScope {
  const original = Object.getOwnPropertyDescriptor(stream, WRITE);
  const descriptor = file === undefined ? undefined : openSync(file, 'w');
  const kept: string[] = [];
  function write(chunk: unknown, ...rest: unknown[]): boolean {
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
  }
  Object.defineProperty(stream, WRITE, { value: write, configurable: true, writable: true });
  return {
    text: () => kept.join(''),
    restore() {
      replaceWrite(stream, original);
      if (descriptor !== undefined) {
        closeSync(descriptor);
      }
    },
  };
}
