import { literalAt } from '../kotlin-source.mts';
import type { Literal, Scanned } from '../typed/scan-shapes.mts';
import type { Span } from '../typed/rule-shapes.mts';

export function isManuallyEscaped(literal: Literal, index: number): boolean {
  const slashes = (/\\*$/.exec(literal.text.slice(0, index))?.[0] ?? '').length;
  return literal.raw ? slashes % 2 === 1 : slashes % 4 === 2;
}

export function endsWithEscape(scanned: Scanned, operand: Span | undefined): boolean {
  const literal = operand === undefined ? undefined : literalAt(scanned, operand.start);
  return (
    literal !== undefined &&
    literal.end === operand?.end &&
    isManuallyEscaped(literal, literal.text.length)
  );
}
