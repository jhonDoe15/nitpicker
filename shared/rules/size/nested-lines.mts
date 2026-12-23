import { numberOr, textOf } from '../../values/readers.mts';

type FunctionEntry = { readonly [field: string]: unknown };

type Span = { readonly entry: FunctionEntry; readonly start: number; readonly end: number };

function spanOf(entry: FunctionEntry): Span {
  return {
    entry,
    start: numberOr(entry['start'], Number.NaN),
    end: numberOr(entry['end'], Number.NaN),
  };
}

function isNested(inner: Span, outer: Span): boolean {
  const inside = outer.start <= inner.start && inner.end <= outer.end;
  const narrower = inner.end - inner.start < outer.end - outer.start;
  return (
    inside &&
    (narrower || textOf(inner.entry['name']).startsWith(`${textOf(outer.entry['name'])}.`))
  );
}

function ownLines(spans: readonly Span[], limit: number): Map<FunctionEntry, number> {
  const counted = new Map<FunctionEntry, number>();
  const reported: Span[] = [];
  const innermostFirst = spans.toSorted(
    (left, right) =>
      left.end - left.start - (right.end - right.start) ||
      textOf(right.entry['name']).length - textOf(left.entry['name']).length,
  );
  for (const span of innermostFirst) {
    const nested = reported.filter((other) => isNested(other, span));
    const outermost = nested.filter(
      (other) => !nested.some((wider) => wider !== other && isNested(other, wider)),
    );
    const repeated = outermost.reduce((total, other) => total + other.end - other.start, 0);
    const lines = numberOr(span.entry['lines'], Number.NaN) - repeated;
    counted.set(span.entry, lines);
    if (lines > limit) {
      reported.push(span);
    }
  }
  return counted;
}

export function withoutReportedNestedLines(
  functions: readonly FunctionEntry[],
  limit: number,
): (entry: FunctionEntry) => FunctionEntry {
  const byFile = Map.groupBy(functions.map(spanOf), ({ entry }) => textOf(entry['file']));
  const counted = new Map([...byFile.values()].flatMap((spans) => [...ownLines(spans, limit)]));
  return (entry) => {
    const lines = counted.get(entry);
    return lines === undefined || lines === entry['lines'] ? entry : { ...entry, lines };
  };
}
