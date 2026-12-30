import { messageOf } from '../../../../../../shared/values/readers.mts';

type Open = '{' | '[';

export type Entry = {
  readonly key: string;
  readonly value: JsonValue;
  readonly blankAfter: boolean;
};

export type Group = {
  readonly open: Open;
  readonly entries: readonly Entry[];
  readonly breaks: boolean;
};

/** A value with its text on one line. */
export type JsonValue =
  | { readonly kind: 'number' | 'word'; readonly text: string }
  | { readonly kind: 'group'; readonly text: string; readonly group: Group };

type Place = { readonly text: string; readonly end: number };

type OpenGroup = {
  readonly open: Open;
  readonly startsOnNextLine: boolean;
  readonly entries: Entry[];
  key: string;
};

export class NotPlainJsonError extends Error {}

const TOKEN = /[{}[\]]|"(?:[^"\\]|\\.)*"(?:\s*:)?|[^\s{}[\],:"]+/gu;
const NUMBER_START = /^[-\d]/u;
const PLAIN_NUMBER = /^-?(?:0|[1-9]\d*)(?:\.\d*[1-9])?$/u;
const BLANK_LINE_AFTER_COMMA = /\s*,[^\S\n]*\n[^\S\n]*\n/uy;
const LINE_BREAK_AHEAD = /[^\S\n]*\n/uy;
const SHORT_GROUP = 2;

/** The value of a JSON text. Throws `NotPlainJsonError` when it is not JSON. */
export function parsedJson(text: string): unknown {
  try {
    return JSON.parse(text);
  } catch (error) {
    throw new NotPlainJsonError(messageOf(error), { cause: error });
  }
}

function continuesWith(text: string, at: number, pattern: RegExp): boolean {
  pattern.lastIndex = at;
  return pattern.test(text);
}

function longGroupOpen({ value }: Entry): string | undefined {
  return value.kind === 'group' && value.group.entries.length >= SHORT_GROUP
    ? value.group.open
    : undefined;
}

function breaksOf({ open, entries, startsOnNextLine }: OpenGroup): boolean {
  if (entries.some(({ value }) => value.kind === 'group' && value.group.breaks)) {
    return true;
  }
  if (open === '{') {
    return entries.length > 0 && (startsOnNextLine || entries.some(({ blankAfter }) => blankAfter));
  }
  const opens = new Set(entries.map(longGroupOpen));
  return entries.length >= SHORT_GROUP && opens.size === 1 && !opens.has(undefined);
}

function oneLineText({ open, entries }: Group): string {
  const inside = entries.map(({ key, value }) => `${key}${value.text}`).join(', ');
  if (open === '[') {
    return `[${inside}]`;
  }
  return entries.length === 0 ? '{}' : `{ ${inside} }`;
}

function groupValue(closed: OpenGroup | undefined): JsonValue {
  if (closed === undefined) {
    throw new NotPlainJsonError('an end without a start');
  }
  const { open, entries } = closed;
  const group = { open, entries, breaks: breaksOf(closed) };
  return { kind: 'group', text: oneLineText(group), group };
}

function plainValue(text: string): JsonValue {
  if (!NUMBER_START.test(text)) {
    return { kind: 'word', text };
  }
  if (!PLAIN_NUMBER.test(text)) {
    throw new NotPlainJsonError(`the number ${text}`);
  }
  return { kind: 'number', text };
}

function openGroup(open: Open, startsOnNextLine: boolean): OpenGroup {
  return { open, startsOnNextLine, entries: [], key: '' };
}

function addValue(group: OpenGroup | undefined, value: JsonValue, blankAfter: boolean): void {
  if (group !== undefined) {
    group.entries.push({ key: group.key, value, blankAfter });
    group.key = '';
  }
}

function takePart(groups: OpenGroup[], part: string, { text, end }: Place): void {
  const group = groups.at(-1);
  if (part === '{' || part === '[') {
    groups.push(openGroup(part, continuesWith(text, end, LINE_BREAK_AHEAD)));
  } else if (part.endsWith(':') && group !== undefined) {
    group.key = `${part.slice(0, part.lastIndexOf('"') + 1)}: `;
  } else {
    const isEnd = part === '}' || part === ']';
    const value = isEnd ? groupValue(groups.pop()) : plainValue(part);
    addValue(groups.at(-1), value, continuesWith(text, end, BLANK_LINE_AFTER_COMMA));
  }
}

/** Reads JSON without comments, keeping the texts as written. Throws `NotPlainJsonError` for anything else. */
export function readJson(text: string): JsonValue {
  parsedJson(text);
  const whole = openGroup('[', false);
  const groups = [whole];
  for (const { 0: part, index } of text.matchAll(TOKEN)) {
    takePart(groups, part, { text, end: index + part.length });
  }
  const [entry] = whole.entries;
  if (entry === undefined) {
    throw new NotPlainJsonError('no value');
  }
  return entry.value;
}
