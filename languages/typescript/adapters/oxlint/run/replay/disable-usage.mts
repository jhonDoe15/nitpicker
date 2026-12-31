import type { DisableInterval } from './disable-directives.mts';

type Span = DisableInterval['commentSpan'];

export type UnusedDirective = { readonly message: string; readonly span: Span };

type Chunk = readonly number[];

function matchesRule(interval: DisableInterval, ruleName: string): boolean {
  if (interval.rule === undefined) {
    return true;
  }
  if (ruleName.includes('/')) {
    return interval.rule === ruleName;
  }
  return interval.rule.slice(interval.rule.lastIndexOf('/') + 1) === ruleName;
}

function covers(interval: DisableInterval, span: Span): boolean {
  if (span.start === span.end) {
    const { start, stop } = interval;
    return start < stop && start <= span.start && span.start <= stop;
  }
  if (!(interval.start < span.end && interval.stop > span.start)) {
    return false;
  }
  return !interval.nextLine || span.start >= interval.start;
}

/**
 * The disable directives that turn off `ruleName` over `span`, as oxlint decides it, by their
 * index in `intervals`.
 */
export function suppressing(
  intervals: readonly DisableInterval[],
  { ruleName, span }: { readonly ruleName: string; readonly span: Span },
): number[] {
  return [...intervals.entries()]
    .filter(([, interval]) => matchesRule(interval, ruleName) && covers(interval, span))
    .map(([index]) => index);
}

function sameSpan(left: Span, right: Span): boolean {
  return left.start === right.start && left.end === right.end;
}

/** Consecutive intervals of one comment, the groups oxlint reports unused directives by. */
export function directiveChunks(intervals: readonly DisableInterval[]): Chunk[] {
  const chunks: number[][] = [];
  for (const [index, interval] of intervals.entries()) {
    const last = chunks.at(-1);
    const previous = intervals[index - 1];
    if (
      last !== undefined &&
      previous !== undefined &&
      sameSpan(previous.commentSpan, interval.commentSpan)
    ) {
      last.push(index);
    } else {
      chunks.push([index]);
    }
  }
  return chunks;
}

function intervalAt(intervals: readonly DisableInterval[], index: number): DisableInterval {
  const interval = intervals[index];
  if (interval === undefined) {
    throw new RangeError(`No disable directive at ${String(index)}`);
  }
  return interval;
}

/** The unused-directive reports oxlint gives one chunk, given which of its intervals were used. */
export function unusedDirectives(
  intervals: readonly DisableInterval[],
  chunk: Chunk,
  used: ReadonlySet<number>,
): UnusedDirective[] {
  const unused = chunk
    .filter((index) => !used.has(index))
    .map((index) => intervalAt(intervals, index));
  const first = unused[0];
  if (first === undefined) {
    return [];
  }
  if (unused.length === chunk.length) {
    const message = `Unused ${first.prefix}-disable directive (no problems were reported).`;
    return [{ message, span: first.commentSpan }];
  }
  return unused.map((interval) => ({
    message: `Unused ${interval.prefix}-disable directive (no problems were reported from ${interval.rule ?? 'all'}).`,
    span: interval.nameSpan ?? interval.commentSpan,
  }));
}
