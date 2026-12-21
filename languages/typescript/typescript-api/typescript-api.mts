import type TypeScript from 'typescript';
import { lazyTypeScriptApi } from './lazy-typescript-api.mts';

function member(key: string | symbol): unknown {
  const value: unknown = Reflect.get(lazyTypeScriptApi(), key);
  return value;
}

const handler: ProxyHandler<typeof TypeScript> = {
  get: (_target, key) => member(key),
  has: (_target, key) => Reflect.has(lazyTypeScriptApi(), key),
  ownKeys: () => Reflect.ownKeys(lazyTypeScriptApi()),
  getOwnPropertyDescriptor: (_target, key) => {
    const descriptor = Reflect.getOwnPropertyDescriptor(lazyTypeScriptApi(), key);
    return descriptor === undefined ? undefined : { ...descriptor, configurable: true };
  },
};

const placeholder: typeof TypeScript = Object.create({});

export const ts: typeof TypeScript = new Proxy(placeholder, handler);
