import type { Token } from '../../reuse/jvm-reuse-types.mts';

export const IDENTIFIER = 'identifier';
export const STATEMENT_WINDOW = 400;
export const NAME_WINDOW = 64;
export const DEPTH_STEP: ReadonlyMap<string, number> = new Map<string, number>([
  ['(', 1],
  ['[', 1],
  [')', -1],
  [']', -1],
]);

/** The identifier names among `tokens`, which a literal's owner class can be reached by. */
export function identifiersOf(tokens: readonly Token[]): Set<string> {
  const names = new Set<string>();
  for (const { kind, text } of tokens) {
    if (kind === IDENTIFIER) {
      names.add(text);
    }
  }
  return names;
}

const HEADER_TOKENS = new Set(['.', ',', '<', '>', '?', '[', ']', 'throws']);
const DECLARATION_WORDS = new Set(['class', 'interface', 'enum', 'record', 'object', 'new']);

const HEADER_ENDS = new Set([';', '{', '}']);

function walkedBackwards(tokens: readonly Token[], from: number, to: number) {
  return tokens
    .slice(from, to)
    .map((token, offset) => ({ token, at: from + offset }))
    .toReversed();
}

function declaresType(tokens: readonly Token[], close: number): boolean {
  let depth = 0;
  for (const { token } of walkedBackwards(
    tokens,
    Math.max(0, close - STATEMENT_WINDOW),
    close + 1,
  )) {
    depth += DEPTH_STEP.get(token.text) ?? 0;
    if (depth === 0 && HEADER_ENDS.has(token.text)) {
      return false;
    }
    if (depth === 0 && DECLARATION_WORDS.has(token.text)) {
      return true;
    }
  }
  return false;
}

function isHeaderToken({ text, kind }: Token): boolean {
  return HEADER_TOKENS.has(text) || (kind === IDENTIFIER && !DECLARATION_WORDS.has(text));
}

function opensBody(tokens: readonly Token[], open: number): boolean {
  for (const { token, at } of walkedBackwards(tokens, Math.max(0, open - NAME_WINDOW), open)) {
    if (token.text === ')') {
      return !declaresType(tokens, at);
    }
    if (!isHeaderToken(token)) {
      return false;
    }
  }
  return false;
}

const BRACE_STEP = new Map<string, number>([
  ['{', 1],
  ['}', -1],
]);

function closingBrace(tokens: readonly Token[], open: number): number {
  let depth = 0;
  for (const [offset, { text }] of tokens.slice(open).entries()) {
    depth += BRACE_STEP.get(text) ?? 0;
    if (depth === 0) {
      return open + offset;
    }
  }
  return tokens.length - 1;
}

type Body = { readonly open: number; readonly end: number };

function methodBodies(tokens: readonly Token[]): Body[] {
  const bodies: Body[] = [];
  let resume = 0;
  for (const [index, token] of tokens.entries()) {
    const starts = index >= resume && token.text === '{' && opensBody(tokens, index);
    if (starts) {
      const end = closingBrace(tokens, index);
      bodies.push({ open: index, end });
      resume = end + 1;
    }
  }
  return bodies;
}

/** For a token index: the identifiers of the method body around it, or of everything outside bodies. */
export function methodScopes(tokens: readonly Token[]): (index: number) => Set<string> {
  const bodies = methodBodies(tokens);
  const inside = new Uint8Array(tokens.length);
  for (const { open, end } of bodies) {
    inside.fill(1, open, end + 1);
  }
  const outside = identifiersOf(tokens.filter((_, index) => inside[index] === 0));
  const scopes = bodies.map((body) => ({
    ...body,
    names: identifiersOf(tokens.slice(body.open, body.end + 1)),
  }));
  return (index) => scopes.find(({ open, end }) => open <= index && index <= end)?.names ?? outside;
}
