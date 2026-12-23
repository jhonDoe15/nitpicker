import type { JavaOutline, Member } from './members.mts';

export const MINIMUM_LINES = 5;

export type Window = { readonly line: number; readonly endLine: number };

export type OutlinedWindow = { readonly outline: JavaOutline; readonly window: Window };

const MODULE_LINE = /^\s*(?:package|import)\s/;

function linesOf(member: Window, window: Window): number[] {
  const first = Math.max(member.line, window.line);
  const length = Math.max(0, Math.min(member.endLine, window.endLine) - first + 1);
  return Array.from({ length }, (_, offset) => first + offset);
}

export function linesOfMember({ start, end }: Member, window: Window): number[] {
  return linesOf({ line: start, endLine: end }, window);
}

export function codeLineNumbers({ outline, window }: OutlinedWindow): number[] {
  return linesOf(window, window).filter((line) => {
    const text = outline.lines[line - 1] ?? '';
    return text.trim() !== '' && !MODULE_LINE.test(text);
  });
}

export function touched({ outline, window }: OutlinedWindow): Member[] {
  return outline.members.filter(
    (member) => member.start <= window.endLine && window.line <= member.end,
  );
}
