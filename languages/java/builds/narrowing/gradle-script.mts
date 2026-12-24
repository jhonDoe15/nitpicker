import type { GradleStatement } from '../typed/narrowing-types.mts';
import { textOf } from '../../../../shared/values/readers.mts';
import { drawnItems } from '../../../../shared/traversal.mts';

type ScriptState = {
  readonly statements: GradleStatement[];
  readonly path: string[];
  buffer: string;
  depth: number;
};
type ScriptPart = { readonly text: string; readonly isComment: boolean };
type LastCode = { readonly before: string; readonly spaced: boolean };

const OPENERS = new Set(['(', '[']);
const CLOSERS = new Set([')', ']']);
const CONTINUES = /[,=+.]\s*$/u;
const LINES_INTERPOLATED = String.raw`\$\{(?:[^{}"']|"[^"\n]*"|'[^'\n]*'|\{[^{}]*\})*\}`;
const TOKEN = new RegExp(
  [
    String.raw`"""[\s\S]*?(?:"""|$)`,
    String.raw`'''[\s\S]*?(?:'''|$)`,
    String.raw`"(?:\\[\s\S]|${LINES_INTERPOLATED}|\$(?!${LINES_INTERPOLATED.slice(2)})|[^"\\$\n])*"`,
    String.raw`'(?:\\[\s\S]|[^'\\\n])*'`,
    String.raw`//[^\n]*`,
    String.raw`/\*[\s\S]*?(?:\*/|$)`,
    String.raw`[\s\S]`,
  ].join('|'),
  'uy',
);
const INTERPOLATION = String.raw`\$\{[^{}]*\}`;
const SLASHY = new RegExp(
  [
    String.raw`/(?![/*])(?:\\/|${INTERPOLATION}|\$(?!\{[^{}]*\})|[^/$\n])+/`,
    String.raw`\$/(?:\$[$/]|${INTERPOLATION}|\$(?![$/]|\{[^{}]*\})|/(?!\$)|[^$/])*/\$`,
  ].join('|'),
  'uy',
);
const COMMENT = /^\/[*/]/u;
const WORD_CHARACTER = /^[\p{L}\p{N}_$]$/u;
const OPERAND_END = /(?:[\p{L}\p{N}_$)\]}"`\\]|\+\+|--|!!)$/u;
const DOUBLED = /^[-+!]$/u;
const KEYWORD_BEFORE_OPERAND = /^(?:return|in|case|assert|throw|else|do)$/u;
const STRING_END = '"';

function matchAt(pattern: RegExp, text: string, position: number): string | undefined {
  pattern.lastIndex = position;
  return pattern.exec(text)?.[0];
}

function endsOperand(before: string): boolean {
  return OPERAND_END.test(before) && !KEYWORD_BEFORE_OPERAND.test(before);
}

function wordBefore({ before, spaced }: LastCode, token: string): string {
  if (token.length > 1) {
    return STRING_END;
  }
  const continues =
    (WORD_CHARACTER.test(token) && WORD_CHARACTER.test(before.slice(-1))) ||
    (DOUBLED.test(token) && token === before);
  return continues && !spaced ? before + token : token;
}

function nextCode(last: LastCode, token: string): LastCode {
  return /^\s$/u.test(token)
    ? { before: last.before, spaced: true }
    : { before: wordBefore(last, token), spaced: false };
}

function scriptParts(text: string): ScriptPart[] {
  const parts: ScriptPart[] = [];
  let last: LastCode = { before: '', spaced: false };
  let position = 0;
  function draw(): { readonly token: string; readonly isSlashy: boolean } | undefined {
    if (position >= text.length) {
      return undefined;
    }
    const slashy = endsOperand(last.before) ? undefined : matchAt(SLASHY, text, position);
    const token = textOf(slashy ?? matchAt(TOKEN, text, position));
    position += token.length;
    return { token, isSlashy: slashy !== undefined };
  }
  for (const { token, isSlashy } of drawnItems(draw)) {
    const isComment = !isSlashy && COMMENT.test(token);
    parts.push({ text: token, isComment });
    if (!isComment) {
      last = nextCode(last, token);
    }
  }
  return parts;
}

export function gradleTokens(text: string): string[] {
  return scriptParts(text).flatMap((part) => (part.isComment ? [] : [part.text]));
}

export function withoutGradleComments(text: string): string {
  return scriptParts(text)
    .map((part) => (part.isComment ? ' ' : part.text))
    .join('');
}

function normalized(text: string): string {
  return text.replaceAll(/\s+/gu, ' ').trim();
}

function flush(state: ScriptState): void {
  const statement = normalized(state.buffer);
  if (statement !== '') {
    state.statements.push({ path: [...state.path], text: statement });
  }
  state.buffer = '';
}

function endsStatement(state: ScriptState, token: string): boolean {
  return token === ';' || (token === '\n' && state.depth === 0 && !CONTINUES.test(state.buffer));
}

function consume(state: ScriptState, token: string): void {
  if (token === '{') {
    state.path.push(normalized(state.buffer));
    state.buffer = '';
  } else if (token === '}') {
    flush(state);
    state.path.pop();
  } else if (endsStatement(state, token)) {
    flush(state);
  } else {
    state.depth += OPENERS.has(token) ? 1 : -Number(CLOSERS.has(token) && state.depth > 0);
    state.buffer += token;
  }
}

export function gradleStatements(text: string): GradleStatement[] {
  const state: ScriptState = { statements: [], path: [], buffer: '', depth: 0 };
  for (const token of gradleTokens(text)) {
    consume(state, token);
  }
  flush(state);
  return state.statements;
}

export function quotedGroups(text: string, pattern: RegExp): string[] {
  return [...text.matchAll(pattern)].map((match) => textOf(match[1] ?? match[2]));
}
