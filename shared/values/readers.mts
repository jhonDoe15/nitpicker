import type { Rule } from 'eslint';
import { appendAll } from '../lists/lists.mts';

export type Fields = Readonly<Record<string, unknown>>;

export function withoutByteOrderMark(text: string): string {
  return text.startsWith('\uFEFF') ? text.slice(1) : text;
}

export function parseJson(text: string): unknown {
  return JSON.parse(text);
}

export function textOf(value: unknown): string {
  return typeof value === 'string' ? value : String(value);
}

export function optionalText(value: unknown): string | undefined {
  return typeof value === 'string' ? value : undefined;
}

export function textsOf(value: unknown): string[] {
  return Array.isArray(value) ? value.map(textOf) : [];
}

export function fieldOf(value: unknown, key: string): unknown {
  return typeof value === 'object' && value !== null ? Reflect.get(value, key) : undefined;
}

function exportsFunction<Module>(value: unknown, name: keyof Module & string): value is Module {
  return typeof fieldOf(value, name) === 'function';
}

export function moduleExporting<Module>(
  loaded: unknown,
  name: keyof Module & string,
  problem: string,
): Module {
  if (!exportsFunction<Module>(loaded, name)) {
    throw new TypeError(problem);
  }
  return loaded;
}

export function fieldsOf(value: unknown): Fields {
  return typeof value === 'object' && value !== null
    ? Object.fromEntries(Object.entries(value))
    : {};
}

/** `fieldsOf` for a value that is only read: an object is given back as it is, not copied. */
export function readFieldsOf(value: unknown): Fields {
  return isPlainObject(value) ? value : fieldsOf(value);
}

export function numberOr(value: unknown, fallback: number): number {
  return typeof value === 'number' ? value : fallback;
}

export function objectOf(value: unknown): object | undefined {
  return typeof value === 'object' && value !== null ? value : undefined;
}

export function listOf(value: unknown): readonly unknown[] {
  return Array.isArray(value) ? value : [];
}

export function messageOf(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

export function asError(problem: unknown): Error {
  return problem instanceof Error ? problem : new Error(String(problem));
}

export function isText(value: unknown): value is string {
  return typeof value === 'string';
}

export function isPlainObject(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

export function isRuleModule(value: unknown): value is Rule.RuleModule {
  return (
    typeof value === 'object' &&
    value !== null &&
    'create' in value &&
    typeof value.create === 'function'
  );
}

export function stringsIn(value: unknown): string[] {
  const found: string[] = [];
  const pending: unknown[] = [value];
  for (const item of pending) {
    if (typeof item === 'string') {
      found.push(item);
    } else if (typeof item === 'object' && item !== null) {
      appendAll(pending, Object.values(fieldsOf(item)));
    }
  }
  return found;
}

export function mappedFields<Mapped>(
  value: unknown,
  map: (found: unknown) => Mapped,
): Record<string, Mapped> {
  return Object.fromEntries(
    Object.entries(fieldsOf(value)).map(([name, found]) => [name, map(found)]),
  );
}

export function textListsOf(value: unknown): Record<string, string[]> {
  return mappedFields(value, textsOf);
}

export function firstLine(text: string): string {
  return text.split('\n', 1).join('');
}

export function hasField(value: Fields, key: string): boolean {
  return Object.hasOwn(value, key) && value[key] !== undefined;
}

export function parseNamedJson(text: string, name: string): unknown {
  try {
    return JSON.parse(text);
  } catch (error) {
    throw new TypeError(`${name} is not valid JSON: ${messageOf(error)}`, { cause: error });
  }
}
