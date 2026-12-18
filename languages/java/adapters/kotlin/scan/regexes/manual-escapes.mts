import { literalAt } from '../kotlin-source.mts';
import type { Literal, Scanned } from '../typed/scan-shapes.mts';
import type { Span } from '../typed/rule-shapes.mts';

const ESCAPE_CYCLE = 4;

export function isManuallyEscaped(literal: Literal, index: number): boolean {
  const before = literal.text.slice(0, index);
  const slashes = before.length - before.replace(/\\+$/u, '').length;
  return literal.raw ? slashes % 2 === 1 : slashes % ESCAPE_CYCLE === 2;
}

export function endsWithEscape(scanned: Scanned, operand: Span | undefined): boolean {
  const literal = operand === undefined ? undefined : literalAt(scanned, operand.start);
  return (
    literal !== undefined &&
    literal.end === operand?.end &&
    isManuallyEscaped(literal, literal.text.length)
  );
}
