import { readFileSync } from 'node:fs';
import { parseJson } from '../../../../../../shared/values/readers.mts';

/** A reference in the data to a plugin or parser object of the registry, by its registry key. */
export type Reference = { readonly $plugin: string } | { readonly $parser: string };

const NUMBER = '$number';
const PLUGIN = '$plugin';
const PARSER = '$parser';

const RULE_DATA_FILE = new URL('rule-meta.generated.json', import.meta.url);

function refused(key: string, what: string): TypeError {
  return new TypeError(`\`${key || 'the value'}\` ${what}, which the rule data cannot hold`);
}

function isPlainObject(value: object): boolean {
  const prototype: unknown = Object.getPrototypeOf(value);
  return Array.isArray(value) || prototype === Object.prototype || prototype === null;
}

function encodedNumber(value: number): unknown {
  return Number.isFinite(value) ? value : { [NUMBER]: String(value) };
}

function cannotBeHeld(value: unknown): boolean {
  return typeof value === 'function' || typeof value === 'symbol' || typeof value === 'bigint';
}

function encodedObject(
  references: ReadonlyMap<unknown, Reference>,
  key: string,
  value: object,
): unknown {
  const reference = references.get(value);
  if (reference !== undefined) {
    return reference;
  }
  if (!isPlainObject(value)) {
    throw refused(key, 'is not a plain object');
  }
  return value;
}

function encodedEntry(
  references: ReadonlyMap<unknown, Reference>,
  key: string,
  value: unknown,
): unknown {
  if (typeof value === 'number') {
    return encodedNumber(value);
  }
  if (cannotBeHeld(value)) {
    throw refused(key, `is a ${typeof value}`);
  }
  return typeof value === 'object' && value !== null
    ? encodedObject(references, key, value)
    : value;
}

/**
 * The value as JSON text: numbers JSON cannot hold become `{ "$number": "NaN" }`, the objects `references` names
 * become their reference, and undefined fields are left out. A function, symbol or class instance is an error, so
 * the data never silently drops what a rule's `meta` holds.
 */
export function encodedText(value: unknown, references: ReadonlyMap<unknown, Reference>): string {
  return JSON.stringify(value, (key: string, entry: unknown) =>
    encodedEntry(references, key, entry),
  );
}

function markOf(value: object): string | undefined {
  const keys = Object.keys(value);
  return keys.length === 1 ? keys[0] : undefined;
}

function decodedEntry(value: unknown, resolve: (reference: Reference) => unknown): unknown {
  if (typeof value !== 'object' || value === null || Array.isArray(value)) {
    return value;
  }
  const mark = markOf(value);
  const marked = mark === undefined ? undefined : String(Reflect.get(value, mark));
  if (mark === NUMBER) {
    return Number(marked);
  }
  if (mark === PLUGIN) {
    return resolve({ $plugin: String(marked) });
  }
  return mark === PARSER ? resolve({ $parser: String(marked) }) : value;
}

/** The value `encodedText` encoded, with each reference replaced by what `resolve` gives for it. */
export function decodedValue(value: unknown, resolve: (reference: Reference) => unknown): unknown {
  if (value === undefined) {
    return undefined;
  }
  return JSON.parse(JSON.stringify(value), (_key: string, entry: unknown) =>
    decodedEntry(entry, resolve),
  );
}

/** The committed rule data, parsed once per process. */
export function readRuleData(file: URL = RULE_DATA_FILE): unknown {
  try {
    return parseJson(readFileSync(file, 'utf8'));
  } catch (error) {
    throw new Error(`${file.pathname} cannot be read: run npm run gen:rules`, { cause: error });
  }
}
