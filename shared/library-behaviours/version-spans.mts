import { isBefore, type BehaviourAnswer, type Release } from './library-behaviours.mts';

export type VersionSpan = { readonly from: Release; readonly before?: Release };

export const FIRST_RELEASE: Release = [0, 0, 0];

export function releaseOf([major = 0, minor = 0, patch = 0]: readonly number[]): Release {
  return [major, minor, patch];
}

export function releaseAfter(parts: readonly number[], index: number): Release {
  return releaseOf(
    parts.slice(0, index + 1).map((part, position) => (position === index ? part + 1 : part)),
  );
}

export function caretIndex(parts: readonly number[]): number {
  const index = parts.findIndex((part) => part > 0);
  return index === -1 ? parts.length - 1 : index;
}

export function overlap(left: VersionSpan, right: VersionSpan): VersionSpan {
  const from = isBefore(left.from, right.from) ? right.from : left.from;
  const before =
    left.before === undefined || (right.before !== undefined && isBefore(right.before, left.before))
      ? right.before
      : left.before;
  return before === undefined ? { from } : { from, before };
}

export function isEmpty({ from, before }: VersionSpan): boolean {
  return before !== undefined && !isBefore(from, before);
}

function isInside(inner: VersionSpan, outer: VersionSpan): boolean {
  return JSON.stringify(overlap(inner, outer)) === JSON.stringify(inner);
}

export function isWithinSpans(release: Release, spans: readonly VersionSpan[]): boolean {
  return spans.some(
    (span) => !isEmpty(overlap({ from: release, before: releaseAfter(release, 2) }, span)),
  );
}

export function spansAnswer(
  declared: readonly VersionSpan[],
  behaviour: readonly VersionSpan[],
): BehaviourAnswer {
  if (declared.every((span) => behaviour.some((outer) => isInside(span, outer)))) {
    return 'holds';
  }
  return declared.every((span) => behaviour.every((outer) => isEmpty(overlap(span, outer))))
    ? 'differs'
    : 'unknown';
}
