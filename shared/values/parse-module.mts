import { createRequire } from 'node:module';
import { fieldOf } from './readers.mts';

export function callModule(name: string, key: string, args: readonly unknown[]): unknown {
  const loaded: unknown = createRequire(import.meta.url)(name);
  const exported = fieldOf(loaded, key);
  if (typeof exported !== 'function') {
    throw new TypeError(`${name} has no ${key} function`);
  }
  return Reflect.apply(exported, loaded, args);
}

export function parseWithModule(name: string, text: string): unknown {
  return callModule(name, 'parse', [text]);
}
