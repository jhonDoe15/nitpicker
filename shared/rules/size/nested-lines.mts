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

export function insideLongFunction(
  functions: readonly FunctionEntry[],
  limit: number,
): (entry: FunctionEntry) => boolean {
  const long = functions
    .filter((entry) => numberOr(entry['lines'], 0) > limit)
    .map((entry) => spanOf(entry));
  const byFile = Map.groupBy(long, ({ entry }) => textOf(entry['file']));
  return (entry) => {
    const span = spanOf(entry);
    return (byFile.get(textOf(entry['file'])) ?? []).some((outer) => isNested(span, outer));
  };
}
