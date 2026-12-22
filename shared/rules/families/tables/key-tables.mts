import type { ReuseDefinition } from '../../facts/typed/reuse-module-types.mts';
import type { KeyTable } from '../typed/family-types.mts';

type Group = { readonly open: string; readonly items: Item[]; readonly start: number; end: number };
type Item = string | Group;
type Entry = { readonly key: string | undefined; readonly kind: string; readonly nested?: Group };
type Parsed = {
  readonly keys: readonly string[];
  readonly plain: boolean;
  readonly uniform: boolean;
  readonly nested: readonly { readonly key: string; readonly group: Group }[];
};

const PAIRS: Readonly<Record<string, string>> = { '(': ')', '[': ']', '{': '}' };
const CLOSERS = new Set(Object.values(PAIRS));
const TRAILERS = new Set([undefined, 'satisfies', 'as']);
const ACCESSORS = new Set(['get', 'set', 'async', '*']);
const STRING_TOKEN = /^\d+:(?<text>.*)$/su;
const NAME_KEY = /^[\p{L}_$][\p{L}\p{N}_$-]*$/u;
const NUMBER_TOKEN = /^\d/u;
const WIDE_KEYS = new Set(['string', 'number', 'symbol', 'PropertyKey', '|']);
const FUNCTION = 'function';
const NAME = 'name';
const VALUE_STARTS: Readonly<Record<string, string>> = {
  true: 'boolean',
  false: 'boolean',
  async: FUNCTION,
  function: FUNCTION,
};

function isGroup(item: Item | undefined): item is Group {
  return typeof item === 'object';
}

function closeGroup(group: Group, parent: Group, index: number): Group {
  group.end = index;
  return parent;
}

function openGroup(parent: Group, token: string, index: number): Group {
  const group: Group = { open: token, items: [], start: index, end: parent.end };
  parent.items.push(group);
  return group;
}

function groupTree(tokens: readonly string[]): Group {
  const root: Group = { open: '', items: [], start: 0, end: tokens.length };
  const parents: Group[] = [];
  let current = root;
  for (const [index, token] of tokens.entries()) {
    const parent = parents.at(-1);
    if (PAIRS[token] !== undefined) {
      parents.push(current);
      current = openGroup(current, token, index);
    } else if (CLOSERS.has(token) && parent !== undefined) {
      current = closeGroup(current, parent, index);
      parents.pop();
    } else {
      current.items.push(token);
    }
  }
  return root;
}

function narrowRecordKey(tokens: readonly string[], start: number): boolean {
  const comma = tokens.indexOf(',', start);
  const key = tokens.slice(start, comma < 0 ? undefined : comma);
  return !key.every((token) => WIDE_KEYS.has(token));
}

function isChecked(tokens: readonly string[]): boolean {
  if (tokens.includes('Partial')) {
    return false;
  }
  return tokens.some((token, index) =>
    token === 'Record' && tokens[index + 1] === '<'
      ? narrowRecordKey(tokens, index + 2)
      : token === 'in' && tokens[index - 2] === '[',
  );
}

function entries(group: Group): Item[][] {
  const split: Item[][] = [[]];
  let angles = 0;
  for (const item of group.items) {
    angles = Math.max(0, angles + Number(item === '<') - Number(item === '>'));
    if (item === ',' && angles === 0) {
      split.push([]);
    } else {
      split.at(-1)?.push(item);
    }
  }
  return split.filter((parts) => parts.length > 0);
}

function keyText(item: Item | undefined): string | undefined {
  if (item === undefined || isGroup(item)) {
    return undefined;
  }
  const text = STRING_TOKEN.exec(item)?.groups?.['text'] ?? item;
  return NAME_KEY.test(text) ? text : undefined;
}

function groupKind(open: string): string {
  if (open === '(') {
    return FUNCTION;
  }
  return open === '[' ? 'array' : 'object';
}

function valueKind(value: Item | undefined): string {
  if (value === undefined) {
    return NAME;
  }
  if (isGroup(value)) {
    return groupKind(value.open);
  }
  if (STRING_TOKEN.test(value)) {
    return 'string';
  }
  return NUMBER_TOKEN.test(value) ? 'number' : (VALUE_STARTS[value] ?? NAME);
}

function keyAndRest(parts: readonly Item[]): {
  readonly key: string | undefined;
  readonly rest: readonly Item[];
} {
  const [first, second] = parts;
  const isAccessor =
    typeof first === 'string' && ACCESSORS.has(first) && typeof second === 'string';
  return { key: keyText(isAccessor ? second : first), rest: parts.slice(isAccessor ? 2 : 1) };
}

function entryOf(parts: readonly Item[]): Entry {
  const { key, rest } = keyAndRest(parts);
  if (rest[0] !== ':') {
    return { key, kind: isGroup(rest[0]) ? FUNCTION : NAME };
  }
  const value = rest[1];
  const nested = isGroup(value) && value.open === '{' ? { nested: value } : {};
  return { key, kind: valueKind(value), ...nested };
}

function parsedObject(group: Group): Parsed {
  const parsed = entries(group).map(entryOf);
  const keys = parsed.flatMap(({ key }) => (key === undefined ? [] : [key]));
  return {
    keys,
    plain: keys.length === parsed.length,
    uniform: new Set(parsed.map(({ kind }) => kind)).size <= 1,
    nested: parsed.flatMap(({ key, nested }) =>
      key === undefined || nested === undefined ? [] : [{ key, group: nested }],
    ),
  };
}

function textOf(item: Item | undefined): string | undefined {
  return isGroup(item) ? item.open : item;
}

function initializerIndex(items: readonly Item[]): number {
  return items.findIndex(
    (item, index) => isGroup(item) && item.open === '{' && TRAILERS.has(textOf(items[index + 1])),
  );
}

function tableOf(
  definition: ReuseDefinition,
  { name, parsed }: { readonly name: string; readonly parsed: Parsed },
  checked: boolean,
): KeyTable[] {
  if (!parsed.plain) {
    return [];
  }
  const { file, line } = definition;
  return [{ file, name, line, keys: [...new Set(parsed.keys)], checked, uniform: parsed.uniform }];
}

export function keyTables(definition: ReuseDefinition): KeyTable[] {
  if (definition.kind !== 'const') {
    return [];
  }
  const { tokens } = definition;
  const { items } = groupTree(tokens);
  const start = initializerIndex(items);
  const initializer = items[start];
  if (!isGroup(initializer)) {
    return [];
  }
  const checked = isChecked([
    ...tokens.slice(0, initializer.start),
    ...tokens.slice(initializer.end + 1),
  ]);
  const outer = parsedObject(initializer);
  const nestedTables = outer.nested.flatMap(({ key, group }) =>
    tableOf(
      definition,
      { name: `${definition.name}.${key}`, parsed: parsedObject(group) },
      checked,
    ),
  );
  return [
    ...tableOf(definition, { name: definition.name, parsed: outer }, checked),
    ...nestedTables,
  ];
}
