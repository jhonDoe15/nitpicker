import { backward, forward, startsNewLine } from './source/source-file.mts';
import { isComparison } from './sinks.mts';
import type { SourceFile, Span } from './sum-types.mts';
import type { Token } from '../../reuse/jvm-reuse-types.mts';

const DELIMITERS = new Set([
  ',',
  ';',
  '{',
  '}',
  '(',
  ')',
  '[',
  ']',
  '=',
  '&&',
  '||',
  '?',
  ':',
  '->',
  '+=',
  '-=',
  '*=',
  '/=',
  '?:',
  '!',
  'return',
  'val',
  'var',
  'in',
  'until',
  'downTo',
  '..',
  '..<',
  'else',
  'case',
  'throw',
  'is',
]);

function stopsAt(token: Token | undefined, extra: readonly string[]): boolean {
  const text = token?.text ?? '';
  return DELIMITERS.has(text) || isComparison(text) || extra.includes(text);
}

export function spanBack(source: SourceFile, last: number, extra: readonly string[]): Span {
  let from = last + 1;
  for (const { index, start, group } of backward(source, last)) {
    if (!group && stopsAt(source.tokens[index], extra)) {
      break;
    }
    from = start;
  }
  return { from, to: last + 1 };
}

export function spanForward(source: SourceFile, first: number, extra: readonly string[]): Span {
  const { tokens } = source;
  let to = first;
  for (const { index, end, group } of forward(source, first)) {
    const stops = stopsAt(tokens[index], extra) || (index > first && startsNewLine(tokens, index));
    if (!group && stops) {
      break;
    }
    to = end;
  }
  return { from: first, to };
}
