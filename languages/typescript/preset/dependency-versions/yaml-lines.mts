import { leadingSpaces } from '../../../../shared/conventions/lines.mts';
import { textOf } from '../../../../shared/values/readers.mts';

export const QUOTES = /^["']|["']$/gu;

export function isContent(line: string): boolean {
  const trimmed = line.trim();
  return trimmed !== '' && !trimmed.startsWith('#');
}

type Block = { readonly start: number; readonly end: number; readonly indent: number };

function keyedValue(line: string, key: string): string | undefined {
  const trimmed = line.trim();
  const quoted = [key, `'${key}'`, `"${key}"`].find((form) => trimmed.startsWith(`${form}:`));
  return quoted === undefined ? undefined : trimmed.slice(quoted.length + 1).trim();
}

export function blockEnd(lines: readonly string[], { start, end, indent }: Block): number {
  const next = lines.findIndex(
    (line, index) =>
      index >= start && index < end && isContent(line) && leadingSpaces(line) <= indent,
  );
  return next === -1 ? end : next;
}

function childOf(lines: readonly string[], block: Block, key: string) {
  const first = lines.findIndex(
    (line, index) =>
      index >= block.start &&
      index < block.end &&
      isContent(line) &&
      leadingSpaces(line) > block.indent,
  );
  if (first === -1) {
    return undefined;
  }
  const indent = leadingSpaces(textOf(lines[first]));
  const index = lines.findIndex(
    (line, at) =>
      at >= first &&
      at < block.end &&
      isContent(line) &&
      leadingSpaces(line) === indent &&
      keyedValue(line, key) !== undefined,
  );
  if (index === -1) {
    return undefined;
  }
  const value = textOf(keyedValue(textOf(lines[index]), key));
  const start = index + 1;
  return {
    value,
    block: { start, end: blockEnd(lines, { start, end: block.end, indent }), indent },
  };
}

export function yamlValue(lines: readonly string[], keys: readonly string[]): string | undefined {
  let block: Block = { start: 0, end: lines.length, indent: -1 };
  let value = '';
  for (const key of keys) {
    const child = childOf(lines, block, key);
    if (child === undefined) {
      return undefined;
    }
    ({ value, block } = child);
  }
  return value === '' ? undefined : value.replaceAll(QUOTES, '');
}
