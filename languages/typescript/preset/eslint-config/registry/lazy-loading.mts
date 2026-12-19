import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
import { fieldOf } from '../../../../../shared/values/readers.mts';

const requireHere = createRequire(import.meta.url);
const modules = new Map<string, unknown>();

/** Where a lazily loaded value comes from: a module URL and how to find the value in that module. */
export type LazySource = {
  readonly url: string;
  readonly pick: (module: unknown) => unknown;
};

function picked(source: LazySource, module: unknown): unknown {
  const value = source.pick(module);
  if (value === undefined) {
    throw new TypeError(`${source.url} does not hold the value nitpicker's lint policy names`);
  }
  return value;
}

/** The value, loading its module synchronously the first time any value of that module is asked for. */
export function loadedValue(source: LazySource): unknown {
  if (!modules.has(source.url)) {
    modules.set(source.url, requireHere(fileURLToPath(source.url)));
  }
  return picked(source, modules.get(source.url));
}

/** Loads the value's module with `import()`, so a later synchronous use finds it loaded. */
export async function preloadValue(source: LazySource): Promise<void> {
  if (!modules.has(source.url)) {
    const module: unknown = await import(source.url);
    modules.set(source.url, module);
  }
  picked(source, modules.get(source.url));
}

function holds(value: unknown, field: string): boolean {
  return typeof value === 'object' && value !== null && Reflect.get(value, field) !== undefined;
}

function defaultOf(module: unknown): unknown {
  return typeof module === 'object' && module !== null ? Reflect.get(module, 'default') : undefined;
}

/**
 * The object of a module that holds `field`: the module's CommonJS exports or default export when that holds it,
 * else the module itself. `import()` and `require()` of one package thus give the same object.
 */
export function pickHolder(module: unknown, field: string): unknown {
  const inner = defaultOf(module);
  return [defaultOf(inner), inner, module].find((holder) => holds(holder, field));
}

/** A field of the object of a module that holds it (see `pickHolder`). */
export function pickField(module: unknown, field: string): unknown {
  return fieldOf(pickHolder(module, field), field);
}
