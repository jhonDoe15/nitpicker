import { analyseSource, type Scopes } from './java-scopes.mts';
import { appendAll } from '../../../../../../shared/lists/items.mjs';

type Token = {
  readonly name: string;
  readonly dotted: boolean;
  readonly call: boolean;
  readonly qualifier: boolean;
};
type Step = { readonly visited: Set<string>; readonly pending: string[] };

const TRANSPARENT = new Set([
  'getBytes',
  'toCharArray',
  'toString',
  'trim',
  'strip',
  'toUpperCase',
  'toLowerCase',
  'decode',
  'decodeBase64',
  'decodeHex',
  'parseHexBinary',
  'getDecoder',
  'getMimeDecoder',
  'getUrlDecoder',
  'valueOf',
  'copyOf',
  'copyOfRange',
  'forName',
  'concat',
  'repeat',
  'substring',
  'append',
  'format',
  'String',
  'StringBuilder',
]);
const WORDS = new Set(['new', 'null', 'true', 'false', 'byte', 'char', 'int', 'long', 'short']);
const LITERAL = /"(?:[^"\\\r\n]|\\.)*"|'(?:[^'\\\r\n]|\\.)*'/gu;
const NUMBER = /\b(?:0[xXbB][\dA-Fa-f_]+|\d[\w.]*)[lLfFdD]?/gu;
const TOKEN = /(\.\s*)?([A-Za-z_$][\w$]*)(\s*[.(])?/gu;
const CONSTANT = /^[A-Z][A-Z0-9_]*$/u;
const MAX_STEPS = 60;

function tokens(expression: string): Token[] {
  const bare = expression
    .replaceAll(LITERAL, '""')
    .replaceAll(NUMBER, '0')
    .replaceAll(/\bthis\s*\./gu, '');
  return [...bare.matchAll(TOKEN)].map(([, dotted, name = '', after = '']) => ({
    name,
    dotted: dotted !== undefined,
    call: after.trim() === '(',
    qualifier: after.trim() === '.',
  }));
}

function isLiteralPart({ name, dotted, call, qualifier }: Token): boolean {
  if (call) {
    return TRANSPARENT.has(name);
  }
  return WORDS.has(name) || (qualifier && /^[A-Z]/u.test(name)) || (dotted && CONSTANT.test(name));
}

function initializersOf({ name, call, dotted }: Token, scopes: Scopes): string[] | undefined {
  const known = call || dotted ? undefined : scopes.initializers(name);
  return known?.length === 0 && !CONSTANT.test(name) ? undefined : known;
}

function expressionStep(
  expression: string,
  scopes: Scopes,
  seen: ReadonlySet<string>,
): Step | undefined {
  const visited = new Set<string>();
  const pending: string[] = [];
  for (const token of tokens(expression)) {
    if (isLiteralPart(token) || seen.has(token.name) || visited.has(token.name)) {
      continue;
    }
    const known = initializersOf(token, scopes);
    if (known === undefined) {
      return undefined;
    }
    visited.add(token.name);
    appendAll(pending, known);
  }
  return { visited, pending };
}

export function isRuntime(
  expression: string,
  { source, offset }: { source: string; offset: number },
): boolean {
  const scopes = analyseSource(source, offset);
  const seen = new Set<string>();
  const queue = [expression];
  for (const [step, current] of queue.entries()) {
    const next = step > MAX_STEPS ? undefined : expressionStep(current, scopes, seen);
    if (next === undefined) {
      return true;
    }
    for (const name of next.visited) {
      seen.add(name);
    }
    appendAll(queue, next.pending);
  }
  return false;
}
