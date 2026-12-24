import childProcess from 'node:child_process';
import fs from 'node:fs';
import nodeModule from 'node:module';
import os from 'node:os';
import path from 'node:path';
import { fieldsOf } from '../../../../../../../shared/values/readers.mts';

export const SPENT_HOST_STATUS = 76;

const NO_STACK_TRACE_HOOK = { prepareStackTrace: undefined };
const WATCHED_EVENTS = ['uncaughtException', 'unhandledRejection'] as const;
const WATCHED_OBJECTS: Readonly<Record<string, object>> = {
  array: Array.prototype,
  function: Function.prototype,
  object: Object.prototype,
  promise: Promise.prototype,
  string: String.prototype,
  'child process': childProcess,
  fs,
  os,
  path,
};
const LOADER_STEPS = ['_load', '_resolveFilename', '_findPath', '_nodeModulePaths'];

function isOwnName(key: string | symbol): boolean {
  return typeof key === 'string' || Symbol.keyFor(key) === undefined;
}

function valuesOf(owner: object, label: string): [string, unknown][] {
  return Reflect.ownKeys(owner)
    .filter(isOwnName)
    .map((key) => {
      const descriptor = Reflect.getOwnPropertyDescriptor(owner, key);
      return [
        `${label} ${String(key)}`,
        descriptor?.get === undefined ? descriptor?.value : undefined,
      ];
    });
}

export function processMarks(): ReadonlyMap<string, unknown> {
  const extensions: unknown = Reflect.get(nodeModule, '_extensions');
  return new Map([
    ...valuesOf(globalThis, 'global'),
    ...Object.entries(WATCHED_OBJECTS).flatMap(([label, owner]) => valuesOf(owner, label)),
    ...valuesOf(fieldsOf(extensions), 'extension'),
    ...LOADER_STEPS.map((step): [string, unknown] => [
      `loader ${step}`,
      Reflect.get(nodeModule, step),
    ]),
    ['compile', Reflect.get(nodeModule.prototype, '_compile')],
    ...WATCHED_EVENTS.map((event): [string, unknown] => [
      `listeners ${event}`,
      process.listenerCount(event),
    ]),
  ]);
}

export function keptStackTraces(): () => void {
  const before = { ...NO_STACK_TRACE_HOOK, ...Error };
  return () => {
    Object.assign(Error, before);
  };
}

export function hasSameMarks(
  before: ReadonlyMap<string, unknown>,
  after: ReadonlyMap<string, unknown>,
): boolean {
  return (
    before.size === after.size &&
    [...after].every(([name, value]) => before.has(name) && Object.is(before.get(name), value))
  );
}
