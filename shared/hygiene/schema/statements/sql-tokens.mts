export type Token = {
  readonly value: string;
  readonly word: string;
  readonly quoted: boolean;
  readonly at: number;
};

export const PAREN: Readonly<Record<string, number>> = { '(': 1, ')': -1 };
const TOKEN =
  /\s+|--[^\n]*|\/\*[\s\S]*?\*\/|"(?:[^"]|"")*"|`[^`]*`|\[[^\]]*\]|'(?:[^']|'')*'|[\w$]+|[^\s\w$]/gu;
const SKIPPED = /^(?:\s|--|\/\*)/u;
const QUOTED = /^["`[]/u;
const NAME_TOKENS = 5;

export function tokensOf(text: string, offset: number): Token[] {
  return [...text.matchAll(TOKEN)]
    .filter(([value]) => !SKIPPED.test(value))
    .map((match) => {
      const [value] = match;
      const quoted = QUOTED.test(value);
      const plain = quoted ? value.slice(1, -1) : value;
      return { value: plain, word: plain.toLowerCase(), quoted, at: offset + match.index };
    });
}

export function mark(token: Token | undefined): string {
  return token === undefined || token.quoted ? '' : token.value;
}

export function isWord(token: Token | undefined, word: string): boolean {
  return token !== undefined && !token.quoted && token.word === word;
}

export function skipped(
  tokens: readonly Token[],
  start: number,
  words: ReadonlySet<string>,
): number {
  const found = tokens.slice(start).findIndex((token) => token.quoted || !words.has(token.word));
  return found < 0 ? tokens.length : start + found;
}

export function nameAt(
  tokens: readonly Token[],
  start: number,
): { readonly name: string | undefined; readonly next: number } {
  let next = start;
  let name: Token | undefined;
  let done = false;
  for (const [offset, token] of tokens.slice(start, start + NAME_TOKENS).entries()) {
    if (!done && start + offset === next) {
      name = token;
      done = mark(tokens[next + 1]) !== '.';
      next += done ? 1 : 2;
    }
  }
  return { name: name?.word, next: Math.max(next, start + 1) };
}

export function closing(tokens: readonly Token[], open: number): number {
  let depth = 0;
  for (const [offset, token] of tokens.slice(open).entries()) {
    depth += PAREN[mark(token)] ?? 0;
    if (depth === 0) {
      return open + offset;
    }
  }
  return tokens.length;
}
