const WORD = /[A-Z]+(?![a-z])|[A-Z]?[a-z]+|\d+/gu;
const IDENTIFIER = /^[A-Za-z_$][\w$]*$/u;
const STRING_TOKEN = /^\d+:(?<text>.*)$/su;
const EXTENSION = /\.[^.]*$/u;

export type Bag = { readonly size: number; readonly counts: ReadonlyMap<string, number> };
export type TokenWords = {
  readonly text: string;
  readonly words: readonly string[];
  readonly prefix: string;
};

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

function joined(words: readonly string[]): string {
  return words.length === 0 ? '$' : words.join('-');
}

export function tokenWords(token: string): TokenWords {
  if (IDENTIFIER.test(token)) {
    const words = nameWords(token);
    return { text: joined(words), words, prefix: '' };
  }
  const text = STRING_TOKEN.exec(token)?.groups?.['text'];
  return { text: token, words: text === undefined ? [] : nameWords(text), prefix: 'string:' };
}

/** The token as another module may write it: without the words only the path of its own module has. */
export function neutralToken(
  { text, words, prefix }: TokenWords,
  own: ReadonlySet<string>,
): string {
  return words.some((word) => own.has(word))
    ? `${prefix}${joined(words.filter((word) => !own.has(word)))}`
    : text;
}

export function ownWords(
  words: ReadonlySet<string>,
  other: ReadonlySet<string>,
): ReadonlySet<string> {
  return new Set([...words].filter((word) => !other.has(word)));
}

export function bagOf(tokens: Iterable<readonly [string, number]>): Bag {
  const counts = new Map<string, number>();
  let size = 0;
  for (const [token, count] of tokens) {
    size += count;
    counts.set(token, (counts.get(token) ?? 0) + count);
  }
  return { size, counts };
}

export function bagSimilarity(left: Bag, right: Bag): number {
  const total = left.size + right.size;
  if (total === 0) {
    return 0;
  }
  let shared = 0;
  for (const [token, count] of left.counts) {
    shared += Math.min(count, right.counts.get(token) ?? 0);
  }
  return (2 * shared) / total;
}
