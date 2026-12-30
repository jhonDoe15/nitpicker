import type { Literal, ParsedArguments } from '../fact-types.mts';
import { textOf } from '../../../values/readers.mts';
import { BLOCK_COMMENT } from '../../../patterns/text-patterns.mts';

type MaskState = { braces: number; parens: number };

const STRING_SOURCE =
  String.raw`"(?:\\.|[^"\\\n])*"|'(?:\\.|[^'\\\n])*'|` + '`(?:\\\\.|[^`\\\\])*`';
const BRACKET = String.raw`[(){}[\]]`;
const BRACKET_TOKEN = new RegExp(`${STRING_SOURCE}|${BRACKET}`, 'gu');
const COMMA_TOKEN = new RegExp(`${STRING_SOURCE}|${BRACKET}|,`, 'gu');
const MASK_TOKEN = new RegExp(`${STRING_SOURCE}|[(){}]`, 'gu');
const PAIRS: Readonly<Record<string, string>> = { '(': ')', '{': '}', '[': ']' };
const PAREN: Readonly<Record<string, number>> = { '(': 1, ')': -1 };
const DEPTH: Readonly<Record<string, number>> = {
  '(': 1,
  '{': 1,
  '[': 1,
  ')': -1,
  '}': -1,
  ']': -1,
};
const NON_NEWLINE = /[^\n]/gu;
const SLASH_COMMENT = /^[ \t]*\/\/[^\n]*/gmu;
const HASH_COMMENT = /^[ \t]*#[^\n]*/gmu;

function blank(match: string): string {
  return match.replaceAll(NON_NEWLINE, ' ');
}

export function blankComments(text: string, { hash }: { hash: boolean } = { hash: false }): string {
  return text
    .replaceAll(BLOCK_COMMENT, blank)
    .replaceAll(hash ? HASH_COMMENT : SLASH_COMMENT, blank);
}

export function closingIndex(text: string, open: number): number {
  const opener = text.charAt(open);
  const closer = PAIRS[opener];
  let depth = 0;
  for (const token of text.slice(open).matchAll(BRACKET_TOKEN)) {
    depth += Number(token[0] === opener) - Number(token[0] === closer);
    if (depth === 0) {
      return open + token.index;
    }
  }
  return text.length;
}

function separatorIndexes(text: string): number[] {
  const found: number[] = [];
  let depth = 0;
  for (const token of text.matchAll(COMMA_TOKEN)) {
    depth += DEPTH[token[0]] ?? 0;
    if (token[0] === ',' && depth === 0) {
      found.push(token.index);
    }
  }
  return found;
}

export function splitTopLevel(text: string): { readonly text: string; readonly offset: number }[] {
  const cuts = [-1, ...separatorIndexes(text), text.length];
  return cuts.slice(0, -1).map((cut, position) => ({
    text: text.slice(cut + 1, cuts[position + 1]),
    offset: cut + 1,
  }));
}

const STRING_LITERAL = /^(?:"((?:\\.|[^"\\])*)"|'((?:\\.|[^'\\])*)'|r(?:"([^"]*)"|'([^']*)'))$/u;
const REGEX_LITERAL = /^\/((?:\\.|[^/\\])+)\/[a-z]*$/u;
const NUMBER = /^-?\d+(?:\.\d+)?$/u;
const CLASS_LITERAL = /^@?\w+\.class$/u;
const ASSIGNMENT = /^\s*(\w+)\s*[=:]/u;
const QUOTED_START = /^\s*["'/]/u;
const TRUE = 'true';
const FALSE = 'false';

function quotedValue(text: string): Literal {
  const string = STRING_LITERAL.exec(text);
  if (string === null) {
    return REGEX_LITERAL.exec(text)?.[1];
  }
  const [, double, single, rawDouble, rawSingle] = string;
  return (double ?? single)?.replaceAll('\\\\', '\\') ?? rawDouble ?? rawSingle;
}

function literalValue(raw: string): Literal {
  const text = raw.trim().replace(CLASS_LITERAL, '');
  if (NUMBER.test(text)) {
    return Number(text);
  }
  if (text === TRUE || text === FALSE) {
    return text === TRUE;
  }
  return quotedValue(text);
}

export function parseArguments(text: string): ParsedArguments {
  const named = new Map<string, Literal>();
  const positional: Literal[] = [];
  for (const { text: part } of splitTopLevel(text)) {
    const assignment = QUOTED_START.test(part) ? undefined : (ASSIGNMENT.exec(part) ?? undefined);
    if (assignment !== undefined) {
      named.set(textOf(assignment[1]), literalValue(part.slice(assignment[0].length)));
    } else if (part.trim() !== '') {
      positional.push(literalValue(part));
    }
  }
  return { named, positional };
}

function insideBraces(token: string, state: MaskState): string {
  state.braces += Number(token === '{') - Number(token === '}');
  const closed = token === '}' && state.braces === 0;
  return closed ? token : blank(token);
}

function maskedToken(token: string, state: MaskState): string {
  if (state.braces > 0) {
    return insideBraces(token, state);
  }
  const insideParens = state.parens > 0;
  state.parens = Math.max(0, state.parens + (PAREN[token] ?? 0));
  if (!insideParens && token === '{') {
    state.braces = 1;
  }
  return token;
}

export function topLevelText(body: string): string {
  const state: MaskState = { braces: 0, parens: 0 };
  const parts: string[] = [];
  let done = 0;
  for (const { 0: token, index } of body.matchAll(MASK_TOKEN)) {
    const before = body.slice(done, index);
    parts.push(state.braces > 0 ? blank(before) : before, maskedToken(token, state));
    done = index + token.length;
  }
  const rest = body.slice(done);
  return [...parts, state.braces > 0 ? blank(rest) : rest].join('');
}

const NEWLINE = /\n/g;

export function lineAt(text: string, index: number): number {
  return [...text.slice(0, index).matchAll(NEWLINE)].length + 1;
}
