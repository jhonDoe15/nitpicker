import {
  caretIndex,
  FIRST_RELEASE,
  isEmpty,
  overlap,
  releaseAfter,
  releaseOf,
  type VersionSpan,
} from '../../../../../shared/library-behaviours/version-spans.mts';

const OPERATOR = /^(?:>=|<=|~>|[<>=^~])/u;
const DECORATION = /^v+|[-+].*$/gu;
const VERSION = /^\d+(?:\.\d+){0,2}$/u;
const WILDCARD = /(?:^|\.)(?:[xX*](?:\.\S*)?)?$/u;
const DETACHED_OPERATOR = /(?<=(?:^|\s)(?:>=|<=|~>|[<>=^~]))\s+/gu;
const EVERY_VERSION: VersionSpan = { from: FIRST_RELEASE };

const SPANS: Readonly<Record<string, (parts: readonly number[]) => VersionSpan>> = {
  '>=': (parts) => ({ from: releaseOf(parts) }),
  '>': (parts) => ({ from: releaseAfter(parts, parts.length - 1) }),
  '<': (parts) => ({ from: FIRST_RELEASE, before: releaseOf(parts) }),
  '<=': (parts) => ({ from: FIRST_RELEASE, before: releaseAfter(parts, parts.length - 1) }),
  '^': (parts) => ({ from: releaseOf(parts), before: releaseAfter(parts, caretIndex(parts)) }),
  '~': (parts) => ({
    from: releaseOf(parts),
    before: releaseAfter(parts, Math.min(parts.length - 1, 1)),
  }),
  '=': (parts) => ({
    from: releaseOf(parts),
    before: releaseAfter(parts, parts.length - 1),
  }),
};

function isEveryVersion(text: string, operator: string, version: string): boolean {
  const matchesNothing = operator === '<' || operator === '>';
  const isUnfinished = version === '' && text !== '';
  return !(matchesNothing || isUnfinished);
}

function comparatorSpan(text: string): VersionSpan | undefined {
  const operator = OPERATOR.exec(text)?.[0] ?? '=';
  const version = text.replace(OPERATOR, '').replaceAll(DECORATION, '');
  const numbers = version.replace(WILDCARD, '');
  if (numbers === '') {
    return isEveryVersion(text, operator, version) ? EVERY_VERSION : undefined;
  }
  return VERSION.test(numbers)
    ? SPANS[operator === '~>' ? '~' : operator]?.(numbers.split('.').map(Number))
    : undefined;
}

function alternativeSpan(text: string): VersionSpan | undefined {
  const [lowest = '', highest] = text.split(' - ');
  const comparators =
    highest === undefined
      ? text.trim().replaceAll(DETACHED_OPERATOR, '').split(/\s+/u)
      : [`>=${lowest.trim()}`, `<=${highest.trim()}`];
  let span = EVERY_VERSION;
  for (const comparator of comparators) {
    const read = comparatorSpan(comparator);
    if (read === undefined) {
      return undefined;
    }
    span = overlap(span, read);
  }
  return isEmpty(span) ? undefined : span;
}

export function npmRangeSpans(range: string): VersionSpan[] | undefined {
  const spans = range.split('||').map(alternativeSpan);
  const read = spans.filter((span) => span !== undefined);
  return read.length === spans.length ? read : undefined;
}
