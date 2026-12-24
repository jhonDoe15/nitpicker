import { textAt } from '../../reuse/source/jvm-members.mts';
import { forward, startsNewLine } from '../max-value-sums/source/source-file.mts';
import { OPAQUE } from '../../../../../shared/rules/query-text/query-text.mts';
import type { Token } from '../../reuse/jvm-reuse-types.mts';
import type { BareSource } from '../max-value-sums/sum-types.mts';

export type ChainOperand = {
  readonly from: number;
  readonly to: number;
  readonly literal: boolean;
};
export type Chain = { readonly operands: ChainOperand[]; readonly end: number };

const STOPS = new Set([
  ';',
  ',',
  ')',
  ']',
  '}',
  '?',
  ':',
  '&&',
  '||',
  '==',
  '!=',
  '{',
  '->',
  '=',
  '+=',
]);
const TEMPLATE_PART = /\$\{[^}]*\}|\$[\p{L}_][\p{L}\p{N}_]*/gu;
const TEXT_BLOCK = /^"""\r?\n?([\s\S]*)"""$/u;
const ESCAPE = /\\(u+[\dA-Fa-f]{4}|[0-3]?[0-7]{1,2}|\r\n|[^0-7])/gu;
const KOTLIN_PART = new RegExp(`${ESCAPE.source}|${TEMPLATE_PART.source}`, 'gu');
const ESCAPED: Readonly<Record<string, string>> = {
  b: '\b',
  t: '\t',
  n: '\n',
  f: '\f',
  r: '\r',
  s: ' ',
  '\n': '',
  '\r': '',
  '\r\n': '',
};
const OCTAL = /^[0-7]+$/u;
const UNICODE_ESCAPE_DIGITS = 4;

function decodedEscape(_match: string, escape: string): string {
  if (escape.startsWith('u')) {
    return String.fromCodePoint(Number.parseInt(escape.slice(-UNICODE_ESCAPE_DIGITS), 16));
  }
  if (OCTAL.test(escape)) {
    return String.fromCodePoint(Number.parseInt(escape, 8));
  }
  return ESCAPED[escape] ?? escape;
}

function kotlinPart(match: string, escape: string | undefined): string {
  return escape === undefined ? OPAQUE : decodedEscape(match, escape);
}

function decoded(text: string): string {
  return text.replaceAll(ESCAPE, decodedEscape);
}

export function stringText(token: Token, { kotlin }: { kotlin: boolean }): string {
  const block = TEXT_BLOCK.exec(token.text)?.[1];
  if (block !== undefined && kotlin) {
    return block.replaceAll(TEMPLATE_PART, OPAQUE);
  }
  const text = block ?? token.text.slice(1, -1);
  return kotlin ? text.replaceAll(KOTLIN_PART, kotlinPart) : decoded(text);
}

function stopsOperand(source: BareSource, from: number, index: number): boolean {
  const { tokens } = source;
  const text = textAt(tokens, index);
  const newLine = source.kotlin && index > from && startsNewLine(tokens, index);
  return STOPS.has(text) || text === '+' || newLine;
}

function operandEnd(source: BareSource, from: number): number {
  let end = from;
  for (const { index, end: next, group } of forward(source, from)) {
    if (!group && stopsOperand(source, from, index)) {
      return end;
    }
    end = next;
  }
  return end;
}

export function chainFrom(source: BareSource, start: number): Chain {
  const { tokens } = source;
  const operands: ChainOperand[] = [{ from: start, to: start + 1, literal: true }];
  let end = start + 1;
  const pending = [end];
  for (const position of pending) {
    if (tokens[position]?.text !== '+' || position + 1 >= tokens.length) {
      break;
    }
    const from = position + 1;
    const literal = tokens[from]?.kind === 'string';
    const to = literal ? from + 1 : Math.max(from + 1, operandEnd(source, from));
    operands.push({ from, to, literal });
    end = to;
    pending.push(to);
  }
  return { operands, end };
}

export function chainText(source: BareSource, operands: readonly ChainOperand[]): string {
  return operands
    .map(({ from, literal }) => {
      const token = source.tokens[from];
      return literal && token !== undefined ? stringText(token, { kotlin: source.kotlin }) : OPAQUE;
    })
    .join('');
}
