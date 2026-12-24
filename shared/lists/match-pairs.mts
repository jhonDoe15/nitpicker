export type PairGroups = { readonly key: number; readonly value: number };

export function matchPairs(
  text: string,
  pattern: RegExp,
  { key, value }: PairGroups,
): Map<string, string> {
  return new Map(
    [...text.matchAll(pattern)].map((match): [string, string] => [
      match[key] ?? '',
      match[value] ?? '',
    ]),
  );
}

export function firstGroups(text: string, pattern: RegExp): string[] {
  return [...text.matchAll(pattern)].map((match) => match[1] ?? '');
}
