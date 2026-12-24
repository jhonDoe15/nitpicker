import { textAt } from '../../../reuse/source/jvm-members.mts';
import { openerAt, partnerAt } from '../../hidden-fields/own-regions.mts';
import { BACKOFF_RULE } from '../../../../catalog/rules/review-rule-names.mts';
import { eachFrame } from '../scan.mts';
import type { ValueCheck, ValueFound } from '../scan.mts';
import type { Frame, SourceFile, Span } from '../../max-value-sums/sum-types.mts';

const SHIFTS = new Set(['<<', 'shl']);
const ONES = new Set(['1', '1L', '1l']);
const HINT = /attempt|retr(?:y|ies)|tries|backoff|delay|wait|sleep|failure/iu;
const RELATIONS = new Set(['<', '>', '<=', '>=']);
const SAFE_BOUND = 30;
const MIN_ARGUMENTS_OFFSET = 3;

type Exponent = { readonly text: string; readonly bound: number | undefined };

function exponentOf(source: SourceFile, from: number): Exponent | undefined {
  const { tokens, partner } = source;
  const first = tokens[from];
  if (
    first?.text === 'Math' &&
    textAt(tokens, from + 1) === '.' &&
    textAt(tokens, from + 2) === 'min'
  ) {
    const open = from + MIN_ARGUMENTS_OFFSET;
    const close = partnerAt(source, open);
    const inner = tokens.slice(open + 1, close).map(({ text }) => text);
    const comma = inner.indexOf(',');
    const limit = Number(
      inner
        .slice(comma + 1)
        .join('')
        .replace(/[lL]$/u, ''),
    );
    return { text: inner.slice(0, comma).join(''), bound: limit };
  }
  if (first?.kind === 'identifier' && !['.', '(', '['].includes(textAt(tokens, from + 1))) {
    return { text: first.text, bound: undefined };
  }
  return undefined;
}

function isMultiplied(source: SourceFile, shiftIndex: number): boolean {
  const { tokens, opener, partner } = source;
  const open = openerAt(source, shiftIndex);
  if (open < 0 || textAt(tokens, open) !== '(') {
    return false;
  }
  const before = textAt(tokens, open - 1);
  const after = textAt(tokens, partnerAt(source, open) + 1);
  return before === '*' || after === '*';
}

function isCompared(source: SourceFile, range: Span, name: string): boolean {
  const { tokens } = source;
  return tokens.slice(range.from, range.to).some(({ text }, offset) => {
    const index = range.from + offset;
    return (
      text === name &&
      (RELATIONS.has(textAt(tokens, index + 1)) || RELATIONS.has(textAt(tokens, index - 1)))
    );
  });
}

function isUnbounded(source: SourceFile, range: Span, exponent: Exponent): boolean {
  const bounded =
    exponent.bound === undefined
      ? isCompared(source, range, exponent.text)
      : exponent.bound <= SAFE_BOUND;
  return !bounded;
}

function exponentAt(source: SourceFile, index: number): Exponent | undefined {
  const shifted =
    SHIFTS.has(textAt(source.tokens, index)) &&
    ONES.has(textAt(source.tokens, index - 1)) &&
    isMultiplied(source, index);
  return shifted ? exponentOf(source, index + 1) : undefined;
}

function findIn(source: SourceFile, range: Span, frame: Frame): ValueFound[] {
  const { tokens } = source;
  const start = range.from + 1;
  const found: ValueFound[] = [];
  for (const [offset, { line }] of tokens.slice(start, range.to).entries()) {
    const exponent = exponentAt(source, start + offset);
    const named = exponent !== undefined && (HINT.test(exponent.text) || HINT.test(frame.name));
    if (named && isUnbounded(source, range, exponent)) {
      found.push({ line, name: exponent.text, method: frame.name });
    }
  }
  return found;
}

export const BACKOFF_CHECK: ValueCheck = {
  rule: BACKOFF_RULE,
  find: (source) => eachFrame(source, (range, frame) => findIn(source, range, frame)),
  message: ({ name }, kotlin) =>
    `The delay is multiplied by \`1 ${kotlin ? 'shl' : '<<'} ${name}\`, but nothing ` +
    `keeps \`${name}\` below about 30, so for a large attempt count the product ` +
    `overflows and the delay turns negative or small; cap the exponent, or use ` +
    `\`Math.multiplyExact\` and fall back to the maximum delay.`,
  allowed:
    'Cap the exponent (`Math.min(attempt, 20)`), compare the attempt with a limit ' +
    'first, or use `Math.multiplyExact` and fall back to the maximum delay.',
};
