import type TypeScript from 'typescript';
import { lazyTypeScriptApi } from './lazy-typescript-api.mts';

const handler: ProxyHandler<typeof TypeScript> = {
  get: (_target, key) => Reflect.get(lazyTypeScriptApi(), key),
  has: (_target, key) => Reflect.has(lazyTypeScriptApi(), key),
  ownKeys: () => Reflect.ownKeys(lazyTypeScriptApi()),
  getOwnPropertyDescriptor: (_target, key) => {
    const descriptor = Reflect.getOwnPropertyDescriptor(lazyTypeScriptApi(), key);
    return descriptor === undefined ? undefined : { ...descriptor, configurable: true };
  },
};

export const ts: typeof TypeScript = new Proxy(Object.create(null), handler);
