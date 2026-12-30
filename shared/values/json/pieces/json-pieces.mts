import { closeSync, openSync, writeFileSync } from 'node:fs';
import { appendAll } from '../../../lists/lists.mts';
import { flattened } from './piece-frames.mts';
import { fieldsOf } from '../../readers.mts';
const SPLIT_ITEMS = 256;
const MAX_SPLIT_DEPTH = 8;
const WRITE_BATCH_CHARACTERS = 1024 * 1024;
const INDENT = '  ';

type Members = readonly (readonly [string, unknown])[];
type Child = { readonly child: unknown; readonly indent: string };
type Piece = string | Child;

function isPlainRecord(value: unknown): value is Readonly<Record<string, unknown>> {
  return (
    typeof value === 'object' &&
    value !== null &&
    !Array.isArray(value) &&
    typeof Reflect.get(value, 'toJSON') !== 'function'
  );
}

function isOmitted(value: unknown): boolean {
  return value === undefined || typeof value === 'function' || typeof value === 'symbol';
}

function jsonText(value: unknown, space: string): unknown {
  return JSON.stringify(value, undefined, space);
}

function isOmittedMember(value: unknown): boolean {
  if (isOmitted(value)) {
    return true;
  }
  const converts =
    typeof value === 'object' &&
    value !== null &&
    typeof Reflect.get(value, 'toJSON') === 'function';
  return converts && jsonText(value, '') === undefined;
}

function childrenOf(value: unknown): readonly unknown[] {
  if (Array.isArray(value)) {
    const items: readonly unknown[] = value;
    return items;
  }
  return isPlainRecord(value) ? Object.values(value) : [];
}

function splits(value: unknown): boolean {
  const pending: { readonly value: unknown; readonly depth: number }[] = [{ value, depth: 0 }];
  for (const current of pending) {
    if (Array.isArray(current.value) && current.value.length >= SPLIT_ITEMS) {
      return true;
    }
    if (current.depth < MAX_SPLIT_DEPTH) {
      appendAll(
        pending,
        childrenOf(current.value)
          .filter((item) => typeof item === 'object')
          .map((item) => ({ value: item, depth: current.depth + 1 })),
      );
    }
  }
  return false;
}

function membersOf(value: unknown): Members {
  return Object.entries(fieldsOf(value)).filter(([, item]) => !isOmittedMember(item));
}

function leafText(value: unknown, space: string): string {
  const text = isOmitted(value) ? 'null' : jsonText(value, space);
  return typeof text === 'string' ? text : 'null';
}

function* compactArray(items: readonly unknown[]): Generator<Piece> {
  yield '[\n';
  for (const [index, item] of items.entries()) {
    yield { child: item, indent: '' };
    yield index < items.length - 1 ? ',\n' : '\n';
  }
  yield ']';
}

function* compactObject(members: Members): Generator<Piece> {
  yield '{\n';
  for (const [index, [key, item]] of members.entries()) {
    yield `${JSON.stringify(key)}:`;
    if (splits(item)) {
      yield '\n';
    }
    yield { child: item, indent: '' };
    yield index < members.length - 1 ? ',\n' : '\n';
  }
  yield '}';
}

function* compactValue(value: unknown): Generator<Piece> {
  if (!splits(value)) {
    yield leafText(value, '');
  } else if (Array.isArray(value)) {
    yield* compactArray(value);
  } else {
    yield* compactObject(membersOf(value));
  }
}

export function compactJsonLines(value: unknown): Iterable<string> {
  return flattened(compactValue(value), ({ child }) => compactValue(child));
}

function* prettyArray(items: readonly unknown[], indent: string): Generator<Piece> {
  const inner = indent + INDENT;
  yield '[';
  for (const [index, item] of items.entries()) {
    yield `${index === 0 ? '' : ','}\n${inner}`;
    yield { child: item, indent: inner };
  }
  yield `\n${indent}]`;
}

function* prettyObject(members: Members, indent: string): Generator<Piece> {
  const inner = indent + INDENT;
  yield '{';
  for (const [index, [key, item]] of members.entries()) {
    yield `${index === 0 ? '' : ','}\n${inner}${JSON.stringify(key)}: `;
    yield { child: item, indent: inner };
  }
  yield `\n${indent}}`;
}

function* prettyValue(value: unknown, indent: string): Generator<Piece> {
  if (!splits(value)) {
    yield leafText(value, INDENT).replaceAll('\n', () => `\n${indent}`);
  } else if (Array.isArray(value)) {
    yield* prettyArray(value, indent);
  } else {
    yield* prettyObject(membersOf(value), indent);
  }
}

function prettyChild({ child, indent }: Child): Iterator<Piece> {
  return prettyValue(child, indent);
}

export function prettyJsonPieces(value: unknown): Iterable<string> {
  return flattened(prettyValue(value, ''), prettyChild);
}

function* itemsText(batch: readonly unknown[]): Generator<string> {
  if (batch.length > 0) {
    yield JSON.stringify(batch, undefined, INDENT).slice('['.length, -'\n]'.length);
  }
}

function* splitItemText(item: unknown): Generator<string> {
  yield `\n${INDENT}`;
  yield* flattened(prettyValue(item, INDENT), prettyChild);
}

function* prettyItemGroups(items: Iterable<unknown>): Generator<Iterable<string>> {
  let batch: unknown[] = [];
  for (const item of items) {
    if (splits(item)) {
      yield itemsText(batch);
      yield splitItemText(item);
      batch = [];
    } else if (batch.push(item) === SPLIT_ITEMS) {
      yield itemsText(batch);
      batch = [];
    }
  }
  yield itemsText(batch);
}

export function* prettyJsonItems(items: Iterable<unknown>): Generator<string> {
  let isEmpty = true;
  yield '[';
  for (const group of prettyItemGroups(items)) {
    let isFirst = true;
    for (const piece of group) {
      yield isFirst && !isEmpty ? `,${piece}` : piece;
      isFirst = false;
      isEmpty = false;
    }
  }
  yield isEmpty ? ']' : '\n]';
}

export function writePieces(pieces: Iterable<string>, write: (text: string) => void): void {
  let batch: string[] = [];
  let characters = 0;
  for (const piece of pieces) {
    batch.push(piece);
    characters += piece.length;
    if (characters >= WRITE_BATCH_CHARACTERS) {
      write(batch.join(''));
      batch = [];
      characters = 0;
    }
  }
  if (batch.length > 0) {
    write(batch.join(''));
  }
}

export function writePiecesTo(file: string, pieces: Iterable<string>): void {
  const descriptor = openSync(file, 'w');
  try {
    writePieces(pieces, (text) => {
      writeFileSync(descriptor, text);
    });
  } finally {
    closeSync(descriptor);
  }
}
