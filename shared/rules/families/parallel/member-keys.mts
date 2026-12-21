const WORD = /[A-Z]+(?![a-z])|[A-Z]?[a-z]+|\d+/gu;
const IDENTIFIER = /^[A-Za-z_$][\w$]*$/u;
const STRING_TOKEN = /^\d+:(?<text>.*)$/su;
const EXTENSION = /\.[^.]*$/u;

function nameWords(name: string): string[] {
  return [...name.matchAll(WORD)].map(([word]) => word.toLowerCase());
}

export function pathWords(file: string): ReadonlySet<string> {
  return new Set(file.replace(EXTENSION, '').split('/').flatMap(nameWords));
}

export function memberKeys(name: string, words: ReadonlySet<string>): string[] {
  const parts = nameWords(name);
  const keys = new Set([parts.join('-')]);
  for (const word of new Set(parts.filter((part) => words.has(part)))) {
    const kept = parts.filter((part) => part !== word);
    if (kept.length > 0) {
      keys.add(kept.join('-'));
    }
  }
  return [...keys];
}

function withoutWords(text: string, own: ReadonlySet<string>): string {
  const kept = nameWords(text).filter((word) => !own.has(word));
  return kept.length === 0 ? '$' : kept.join('-');
}

export function neutralTokens(tokens: readonly string[], own: ReadonlySet<string>): string[] {
  return tokens.map((token) => {
    if (IDENTIFIER.test(token)) {
      return withoutWords(token, own);
    }
    const text = STRING_TOKEN.exec(token)?.groups?.['text'];
    return text !== undefined && nameWords(text).some((word) => own.has(word))
      ? `string:${withoutWords(text, own)}`
      : token;
  });
}

export function ownWords(
  words: ReadonlySet<string>,
  other: ReadonlySet<string>,
): ReadonlySet<string> {
  return new Set([...words].filter((word) => !other.has(word)));
}

function counts(tokens: readonly string[]): Map<string, number> {
  const counted = new Map<string, number>();
  for (const token of tokens) {
    counted.set(token, (counted.get(token) ?? 0) + 1);
  }
  return counted;
}

export function bagSimilarity(left: readonly string[], right: readonly string[]): number {
  const total = left.length + right.length;
  if (total === 0) {
    return 0;
  }
  const rightCounts = counts(right);
  let shared = 0;
  for (const [token, count] of counts(left)) {
    shared += Math.min(count, rightCounts.get(token) ?? 0);
  }
  return (2 * shared) / total;
}
