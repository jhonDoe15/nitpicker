import { createRequire } from 'node:module';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { fieldOf } from '../../../../../shared/values/readers.mts';

export type Cruiser = {
  module(relative: string): Promise<unknown>;
  exported(relative: string, name?: string): Promise<unknown>;
  dependency(name: string): unknown;
};

export function call(callee: unknown, parameters: readonly unknown[]): unknown {
  if (typeof callee !== 'function') {
    throw new TypeError('dependency-cruiser no longer exports a function the graph entry calls');
  }
  return Reflect.apply(callee, undefined, parameters);
}

function sourceUrl(root: string, relative: string): string {
  return pathToFileURL(path.join(root, 'src', relative)).href;
}

export function cruiserAt(root: string): Cruiser {
  const required = createRequire(path.join(root, 'package.json'));
  return {
    async module(relative) {
      const loaded: unknown = await import(sourceUrl(root, relative));
      return loaded;
    },
    async exported(relative, name = 'default') {
      return fieldOf(await this.module(relative), name);
    },
    dependency(name) {
      const loaded: unknown = required(name);
      return loaded;
    },
  };
}
