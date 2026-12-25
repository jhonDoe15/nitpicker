import { appendAll, lastOf } from '../../../../../../shared/lists/lists.mts';
import { textAt } from '../../../reuse/source/jvm-members.mts';
import { forward, frameAt } from '../../max-value-sums/source/source-file.mts';
import { topLevelIndexes } from '../../max-value-sums/source/walk.mts';
import { partnerAt } from '../../max-value-sums/source/positions.mts';
import type { SourceFile, Span } from '../../max-value-sums/sum-types.mts';

export type Claim = { readonly test: Span; readonly holds: boolean };
type Sides = { readonly left: Span; readonly order: string; readonly right: Span };

const MAX_DEPTH = 500;
const MODIFIER_REACH = 4;
const TYPED_VALUE_OFFSET = 3;
const SUM_LENGTH = 3;
const DECLARES = new Set(['val', 'var']);
const WHOLE_NUMBER = /^\d[\d_]*L?$/iu;
const MIRRORED: Readonly<Record<string, string>> = { '>': '<', '>=': '<=', '<': '>', '<=': '>=' };
const TRUE_PAST = new Set(['>', '>=', '!=']);
const FALSE_PAST = new Set(['<', '<=', '==']);
const ORDERS = new Set([...TRUE_PAST, ...FALSE_PAST]);

function numberOf(text: string): number | undefined {
  return WHOLE_NUMBER.test(text) ? Number(text.replaceAll(/[_l]/giu, '')) : undefined;
}

function isFixed(source: SourceFile, name: number): boolean {
  const { tokens, kotlin } = source;
  return kotlin
    ? textAt(tokens, name - 1) === 'val'
    : tokens.slice(Math.max(0, name - MODIFIER_REACH), name).some(({ text }) => text === 'final');
}

function endsValue(source: SourceFile, index: number): boolean {
  const { tokens, kotlin } = source;
  const next = tokens[index + 1];
  return next === undefined || next.text === ';' || (kotlin && next.line !== tokens[index]?.line);
}

function valuesGiven(source: SourceFile, name: string, use: number): (number | undefined)[] {
  const { tokens, kotlin } = source;
  const user = frameAt(source, use);
  const isParameter = source.frames.some(({ params }) =>
    params.some((param) => param.name === name),
  );
  if (isParameter) {
    return [];
  }
  return tokens.flatMap(({ text }, index) => {
    if (text !== name) {
      return [];
    }
    const typed = kotlin && textAt(tokens, index + 1) === ':';
    const equals = typed ? index + TYPED_VALUE_OFFSET : index + 1;
    if (textAt(tokens, equals) !== '=') {
      return typed || DECLARES.has(textAt(tokens, index - 1)) ? [undefined] : [];
    }
    const owner = frameAt(source, index);
    const isSeen = owner === undefined || owner === user;
    const isConstant = isSeen && isFixed(source, index) && endsValue(source, equals + 1);
    return [isConstant ? numberOf(textAt(tokens, equals + 1)) : undefined];
  });
}

function wholeNumber(source: SourceFile, { from, to }: Span): number | undefined {
  if (to !== from + 1) {
    return undefined;
  }
  const text = textAt(source.tokens, from);
  const given = numberOf(text) === undefined ? valuesGiven(source, text, from) : [numberOf(text)];
  return given.length === 1 ? given[0] : undefined;
}

function unwrapped(source: SourceFile, span: Span): Span {
  const spans = [span];
  for (const { from, to } of spans) {
    if (textAt(source.tokens, from) === '(' && partnerAt(source, from) === to - 1) {
      spans.push({ from: from + 1, to: to - 1 });
    }
  }
  return lastOf(spans, span);
}

function addedTo(source: SourceFile, { from, to }: Span, counter: string): number | undefined {
  const [first, plus, last] = source.tokens.slice(from, to).map(({ text }) => text);
  const isFirst = first === counter;
  const isSum = to - from === SUM_LENGTH && plus === '+' && isFirst !== (last === counter);
  const at = isFirst ? to - 1 : from;
  return isSum ? wholeNumber(source, { from: at, to: at + 1 }) : undefined;
}

export function stepFrom(source: SourceFile, span: Span, counter: string): number | undefined {
  const { from, to } = unwrapped(source, span);
  if (to === from + 1 && textAt(source.tokens, from) === counter) {
    return 0;
  }
  const step = addedTo(source, { from, to }, counter);
  return step === 0 ? undefined : step;
}

export function splitAt(source: SourceFile, { from, to }: Span, separator: string): Span[] {
  const parts: Span[] = [];
  let start = from;
  for (const index of topLevelIndexes(source, { from, to })) {
    if (textAt(source.tokens, index) === separator) {
      parts.push({ from: start, to: index });
      start = index + 1;
    }
  }
  return [...parts, { from: start, to }];
}

function sidesOf(source: SourceFile, { from, to }: Span): Sides | undefined {
  for (const { index } of forward(source, from)) {
    if (index >= to) {
      return undefined;
    }
    const order = textAt(source.tokens, index);
    if (ORDERS.has(order)) {
      return { left: { from, to: index }, order, right: { from: index + 1, to } };
    }
  }
  return undefined;
}

function comparesPast(source: SourceFile, { test, holds }: Claim, counter: string): boolean {
  const sides = sidesOf(source, test);
  if (sides === undefined) {
    return false;
  }
  const { left, order, right } = sides;
  return [
    { value: left, order, limit: right },
    { value: right, order: MIRRORED[order] ?? order, limit: left },
  ].some(
    ({ value, order: direction, limit }) =>
      (holds ? TRUE_PAST : FALSE_PAST).has(direction) &&
      stepFrom(source, value, counter) !== undefined &&
      (wholeNumber(source, limit) ?? Infinity) <= MAX_DEPTH,
  );
}

function partsOf(source: SourceFile, { test, holds }: Claim): Claim[] {
  const either = splitAt(source, test, '||');
  if (either.length > 1) {
    return holds ? either.map((part) => ({ test: part, holds })) : [];
  }
  const both = splitAt(source, test, '&&');
  if (both.length > 1) {
    return holds ? [] : both.map((part) => ({ test: part, holds }));
  }
  const inner = { from: test.from + 1, to: test.to };
  const isNegated =
    textAt(source.tokens, test.from) === '!' && partnerAt(source, inner.from) === test.to - 1;
  return isNegated ? [{ test: inner, holds: !holds }] : [];
}

export function isSettledPast(source: SourceFile, claim: Claim, counter: string): boolean {
  const claims = [claim];
  for (const { test, holds } of claims) {
    const current = { test: unwrapped(source, test), holds };
    const parts = partsOf(source, current);
    if (parts.length === 0 && comparesPast(source, current, counter)) {
      return true;
    }
    appendAll(claims, parts);
  }
  return false;
}
