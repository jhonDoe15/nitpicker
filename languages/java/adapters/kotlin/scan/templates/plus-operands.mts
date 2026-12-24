import { insideLiteral } from '../kotlin-source.mts';
import type { Span } from '../typed/rule-shapes.mts';
import type { Scanned } from '../typed/scan-shapes.mts';

export function trimmed(code: string, { start, end }: Span): Span {
  const text = code.slice(start, end);
  const from = start + text.length - text.trimStart().length;
  return { start: from, end: from + text.trim().length };
}

export function plusOperands(scanned: Scanned, depths: Int32Array, part: Span): Span[] {
  const { code } = scanned;
  const level = depths[part.start];
  const pluses = [...code.slice(part.start, part.end).matchAll(/\+/g)]
    .map(({ index }) => part.start + index)
    .filter((index) => depths[index] === level && !insideLiteral(scanned, part, index));
  const starts = [part.start, ...pluses.map((index) => index + 1)];
  const ends = [...pluses, part.end];
  return starts.map((start, index) => trimmed(code, { start, end: Number(ends[index]) }));
}
