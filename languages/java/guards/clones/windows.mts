import type { JavaOutline, Member } from './members.mts';

export const MINIMUM_LINES = 5;

export type Window = { readonly line: number; readonly endLine: number };

export type OutlinedWindow = { readonly outline: JavaOutline; readonly window: Window };

const MODULE_LINE = /^\s*(?:package|import)\s/;

export function codeLineNumbers({ outline, window }: OutlinedWindow): number[] {
  const numbers: number[] = [];
  for (let line = window.line; line <= window.endLine; line += 1) {
    const text = outline.lines[line - 1] ?? '';
    if (text.trim() !== '' && !MODULE_LINE.test(text)) {
      numbers.push(line);
    }
  }
  return numbers;
}

export function touched({ outline, window }: OutlinedWindow): Member[] {
  return outline.members.filter(
    (member) => member.start <= window.endLine && window.line <= member.end,
  );
}
