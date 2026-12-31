import { createRequire } from 'node:module';
import type TypeScript from 'typescript';
import { isTypeScriptApi } from '../../../shared/values/boundaries/typescript-guard.mts';
import { cachedValue } from '../../../shared/values/caching/cached-value.mts';
import { selectTypeScriptApi } from './api-selection.mts';

const loaded = new Map<'api', typeof TypeScript>();

export function checkedTypescriptApi(api: unknown): typeof TypeScript {
  if (!isTypeScriptApi(api)) {
    throw new TypeError('The selected TypeScript API does not load');
  }
  return api;
}

export function lazyTypeScriptApi(): typeof TypeScript {
  return cachedValue(loaded, 'api', () => {
    const load: (file: string) => unknown = createRequire(import.meta.url);
    return checkedTypescriptApi(load(selectTypeScriptApi().file));
  });
}
