import type TypeScript from 'typescript';
import { lazyTypeScriptApi } from './lazy-typescript-api.mts';

const handler: ProxyHandler<typeof TypeScript> = {
  get: (_target, key) => Reflect.get(lazyTypeScriptApi(), key),
  has: (_target, key) => Reflect.has(lazyTypeScriptApi(), key),
};

export const ts: typeof TypeScript = new Proxy(Object.create(null), handler);
