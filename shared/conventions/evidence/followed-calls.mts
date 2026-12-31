import type { Counts } from '../convention-types.mts';

export function followedHelpers(
  counts: Counts,
  { minFiles }: { readonly minFiles?: number },
): string[] {
  return Object.entries(counts)
    .filter(
      ([key, count]) => key.startsWith('use:') && count >= (minFiles ?? Number.POSITIVE_INFINITY),
    )
    .map(([key]) => key.slice('use:'.length))
    .filter((name) => (counts[`def:${name}`] ?? 0) > 0);
}
