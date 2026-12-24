import {
  STABLE_NAME,
  WORD,
  namesSecret,
} from '../../../../../shared/rules/stable-keys/stable-key-names.mts';
import { maskedLines } from './masked-lines.mts';

type Line = (line: number) => string | undefined;
type Site = { readonly line: number; readonly column?: number | undefined };

const DEFINITION = /^(\s*)(?:async\s+)?def\s+(\w+)/u;
const HEADER = /^(\s*)(?:(?:async\s+)?def|class)\s+(\w+)/u;
const NAME_BASED_UUID = /\bUUID\s*\(/gu;
const OPENING = new Set(['(', '[', '{']);
const CLOSING = new Set([')', ']', '}']);

function indentOf(text: string): number {
  return text.length - text.trimStart().length;
}

function written(lineOf: Line): string[] {
  const lines: string[] = [];
  for (let line = 1; ; line += 1) {
    const text = lineOf(line);
    if (text === undefined) {
      return lines;
    }
    lines.push(text);
  }
}

function outerNames(code: readonly string[], from: number, indent: number): string[] {
  const names: string[] = [];
  let limit = indent;
  for (let at = from - 1; at >= 0 && limit > 0; at -= 1) {
    const head = HEADER.exec(code[at] ?? '');
    if (head !== null && (head[1] ?? '').length < limit) {
      names.push(head[2] ?? '');
      limit = (head[1] ?? '').length;
    }
  }
  return names;
}

function bracketDepth(text: string): number {
  return [...text].reduce(
    (depth, each) => depth + Number(OPENING.has(each)) - Number(CLOSING.has(each)),
    0,
  );
}

function endOfBody(code: readonly string[], from: number, indent: number): number {
  let depth = 0;
  for (let at = from; at < code.length; at += 1) {
    const text = code[at] ?? '';
    if (at > from && depth <= 0 && text.trim() !== '' && indentOf(text) <= indent) {
      return at;
    }
    depth += bracketDepth(text);
  }
  return code.length;
}

function closingAt(text: string, from: number): number {
  let depth = 0;
  for (let at = from; at < text.length; at += 1) {
    depth += bracketDepth(text[at] ?? '');
    if (depth === 0) {
      return at;
    }
  }
  return -1;
}

function isFedToUuid(code: readonly string[], { line, column }: Site): boolean {
  if (column === undefined) {
    return false;
  }
  const text = code.join('\n');
  const at = code.slice(0, line - 1).join('\n').length + (line > 1 ? 1 : 0) + column - 1;
  return [...text.matchAll(NAME_BASED_UUID)].some((call) => {
    const open = call.index + call[0].length - 1;
    return open < at && at < closingAt(text, open);
  });
}

export function derivesStableKey(lineOf: Line, site: Site): boolean {
  const source = written(lineOf);
  const code = maskedLines(source);
  const target = site.line - 1;
  for (let at = target; at >= 0; at -= 1) {
    const head = DEFINITION.exec(code[at] ?? '');
    const indent = head?.[1]?.length ?? 0;
    if (head === null || (at < target && indent >= indentOf(code[target] ?? ''))) {
      continue;
    }
    const end = endOfBody(code, at, indent);
    const name = head[2] ?? '';
    if (end <= target || !(STABLE_NAME.test(name) || isFedToUuid(code, site))) {
      return false;
    }
    const words = source.slice(at, end).join('\n').match(WORD) ?? [];
    return !namesSecret([
      ...words.filter((word) => word !== 'pass'),
      ...outerNames(code, at, indent),
    ]);
  }
  return false;
}
