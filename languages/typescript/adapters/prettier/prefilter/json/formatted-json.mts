import { appendAll } from '../../../../../../shared/lists/lists.mts';
import {
  type Entry,
  type Group,
  type JsonValue,
  NotPlainJsonError,
  parsedJson,
  readJson,
} from './json-values.mts';

type Place = { readonly indent: string; readonly column: number; readonly width: number };
type BrokenGroup = { readonly group: Group; readonly place: Place; text: string };
type Part = string | BrokenGroup;

const PLAIN_JSON = /\.json$/u;
const PRINTED_LIKE_STRINGIFY = /(?:^|\/)(?:package|package-lock|composer)\.json$/u;
const NOT_ASCII = /[^\x20-\x7e]/gu;
const WIDEST_CHARACTER = 2;
const INDENT = '  ';

function asciiLength(text: string): number {
  return text.replaceAll(NOT_ASCII, '').length;
}

function fits(text: string, room: number): boolean {
  if (asciiLength(text.slice(0, room * WIDEST_CHARACTER)) > room) {
    return false;
  }
  const ascii = asciiLength(text);
  if (ascii > room) {
    return false;
  }
  if (ascii + (text.length - ascii) * WIDEST_CHARACTER > room) {
    throw new NotPlainJsonError('a width that only Prettier knows');
  }
  return true;
}

function separatorOf(entry: Entry | undefined, isLast: boolean): string {
  if (isLast) {
    return '\n';
  }
  return entry?.blankAfter === true ? ',\n\n' : ',\n';
}

function filledNumbers(entries: readonly Entry[], { indent, width }: Place): string {
  if (entries.some(({ blankAfter }) => blankAfter)) {
    throw new NotPlainJsonError('groups of numbers');
  }
  const lines = [''];
  for (const [index, { value }] of entries.entries()) {
    const text = `${value.text}${index === entries.length - 1 ? '' : ','}`;
    const line = lines.at(-1) ?? '';
    if (line !== '' && indent.length + line.length + 1 + text.length > width) {
      lines.push(text);
    } else {
      lines[lines.length - 1] = line === '' ? text : `${line} ${text}`;
    }
  }
  return `${lines.map((line) => `${indent}${line}`).join('\n')}\n`;
}

function isNumberList({ open, entries }: Group): boolean {
  return (
    open === '[' && entries.length > 1 && entries.every(({ value }) => value.kind === 'number')
  );
}

function partOf(value: JsonValue, place: Place): Part {
  if (value.kind !== 'group' || value.group.entries.length === 0) {
    return value.text;
  }
  const { group, text } = value;
  return !group.breaks && fits(text, place.width - place.column)
    ? text
    : { group, place, text: '' };
}

function partsOf({ group, place: { indent, width } }: BrokenGroup): Part[] {
  const inner = `${indent}${INDENT}`;
  const last = group.entries.length - 1;
  return isNumberList(group)
    ? []
    : group.entries.map(({ key, value }, index) => {
        const column = inner.length + key.length + (index === last ? 0 : 1);
        return partOf(value, { indent: inner, column, width });
      });
}

function brokenText({ group, place }: BrokenGroup, parts: readonly Part[]): string {
  const { open, entries } = group;
  const inner = `${place.indent}${INDENT}`;
  if (parts.length === 0) {
    return `[\n${filledNumbers(entries, { ...place, indent: inner })}${place.indent}]`;
  }
  const lines = parts.map((part, index) => {
    const entry = entries[index];
    const text = typeof part === 'string' ? part : part.text;
    return `${inner}${entry?.key ?? ''}${text}${separatorOf(entry, index === entries.length - 1)}`;
  });
  return `${open}\n${lines.join('')}${place.indent}${open === '{' ? '}' : ']'}`;
}

function openedGroup(group: BrokenGroup): { readonly group: BrokenGroup; readonly parts: Part[] } {
  return { group, parts: partsOf(group) };
}

function textOf(value: JsonValue, place: Place): string {
  const root = partOf(value, place);
  if (typeof root === 'string') {
    return root;
  }
  const opened = [openedGroup(root)];
  for (const { parts } of opened) {
    appendAll(opened, parts.filter((part) => typeof part !== 'string').map(openedGroup));
  }
  for (const { group, parts } of opened.toReversed()) {
    group.text = brokenText(group, parts);
  }
  return root.text;
}

function printed(file: string, text: string, width: number): string {
  return PRINTED_LIKE_STRINGIFY.test(file)
    ? JSON.stringify(parsedJson(text), undefined, INDENT)
    : textOf(readJson(text), { indent: '', column: 0, width });
}

/** Whether Prettier reads this file as JSON without comments. */
export function isJsonFile(file: string): boolean {
  return PLAIN_JSON.test(file);
}

/** Whether Prettier surely keeps this JSON file as it is. False also stands for "only Prettier can tell". */
export function isFormattedJson(file: string, text: string, width: number): boolean {
  try {
    return `${printed(file, text, width)}\n` === text;
  } catch (error) {
    if (error instanceof NotPlainJsonError) {
      return false;
    }
    throw error;
  }
}
