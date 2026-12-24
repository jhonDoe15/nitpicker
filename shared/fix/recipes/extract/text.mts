import { smallest } from '../../../lists/lists.mts';
import type { Replacement } from './typed/extract-types.mts';
import { textOf } from '../../../values/readers.mts';

const LEADING_SPACE = /^[ \t]*/u;

export function indentOf(text: string, offset: number): string {
  const lineStart = text.lastIndexOf('\n', offset - 1) + 1;
  return textOf(LEADING_SPACE.exec(text.slice(lineStart, offset))?.[0]);
}

function indentWidth(line: string): number {
  return textOf(LEADING_SPACE.exec(line)?.[0]).length;
}

function dedented(text: string, width: number): string {
  const [first = '', ...rest] = text.split('\n');
  return [first, ...rest.map((line) => line.slice(Math.min(width, indentWidth(line))))].join('\n');
}

export function dedentedToLeast(text: string): string {
  const [, ...rest] = text.split('\n');
  const widths = rest.filter((line) => line.trim() !== '').map(indentWidth);
  return dedented(text, widths.length === 0 ? 0 : smallest(widths));
}

export function indentedBy(text: string, prefix: string): string {
  return text.replaceAll(/^(?=.)/gmu, () => prefix);
}

export function withLineEndingOf(source: string, text: string): string {
  return source.includes('\r\n') ? text.replaceAll(/\r?\n/gu, '\r\n') : text;
}

export function withReplacements(text: string, replacements: readonly Replacement[]): string {
  return replacements
    .toSorted((left, right) => right.start - left.start)
    .reduce(
      (changed, { start, end, text: name }) => changed.slice(0, start) + name + changed.slice(end),
      text,
    );
}
