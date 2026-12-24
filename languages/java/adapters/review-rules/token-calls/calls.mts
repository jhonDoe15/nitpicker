import { textAt } from '../../reuse/source/jvm-members.mts';
import { openerAt, partnerAt } from '../hidden-fields/own-regions.mts';
import { splitTopLevel } from '../max-value-sums/source/source-file.mts';
import type { BareSource, Span } from '../max-value-sums/sum-types.mts';
import type { Token } from '../../reuse/jvm-reuse-types.mts';
import { tokenText } from '../string-calls/calls.mts';

export type TokenCall = {
  readonly name: string;
  readonly index: number;
  readonly open: number;
  readonly close: number;
  readonly line: number;
  readonly receiver: Span | undefined;
  readonly args: Span[];
};

const IDENTIFIER = 'identifier';
const CALL_SEPARATORS = new Set(['.', '?.']);
const QUOTED = /^"([^"\\\n]*)"$/u;

function wordIndex(tokens: readonly Token[], index: number): boolean {
  const kind = tokens[index]?.kind;
  return kind === IDENTIFIER || kind === 'string' || kind === 'number';
}

function groupStart(source: BareSource, at: number): number | undefined {
  const { tokens } = source;
  const text = textAt(tokens, at);
  const pair = partnerAt(source, at);
  if ((text !== ')' && text !== ']') || pair < 0 || pair >= at) {
    return undefined;
  }
  const named = text === ')' && tokens[pair - 1]?.kind === IDENTIFIER;
  return named ? pair - 1 : pair;
}

function receiverStep(source: BareSource, at: number): number | undefined {
  return groupStart(source, at) ?? (wordIndex(source.tokens, at) ? at : undefined);
}

function receiverStart(source: BareSource, dot: number): number {
  let start = dot;
  const pending = [dot - 1];
  for (const at of pending) {
    const found = receiverStep(source, at);
    if (found === undefined) {
      break;
    }
    start = found;
    if (CALL_SEPARATORS.has(textAt(source.tokens, start - 1))) {
      pending.push(start - 2);
    }
  }
  return start;
}

export function methodCalls(source: BareSource): TokenCall[] {
  const { tokens, partner } = source;
  const calls: TokenCall[] = [];
  for (const [index, { text, kind, line }] of tokens.entries()) {
    const open = index + 1;
    const close = partnerAt(source, open);
    const member = CALL_SEPARATORS.has(textAt(tokens, index - 1));
    if (kind !== IDENTIFIER || textAt(tokens, open) !== '(' || close < 0) {
      continue;
    }
    const dot = index - 1;
    calls.push({
      name: text,
      index,
      open,
      close,
      line,
      receiver: member ? { from: receiverStart(source, dot), to: dot } : undefined,
      args: splitTopLevel(source, { from: open + 1, to: close }),
    });
  }
  return calls;
}

export function textOf(source: BareSource, range: Span): string {
  return tokenText(source, range, '');
}

export function shortText(text: string, limit = 40): string {
  const points = Array.from(text);
  return points.length > limit ? `${points.slice(0, limit).join('')}...` : text;
}

export function stringValue(source: BareSource, range: Span | undefined): string | undefined {
  if (range === undefined || range.to - range.from !== 1) {
    return undefined;
  }
  const token = source.tokens[range.from];
  return token?.kind === 'string' ? QUOTED.exec(token.text)?.[1] : undefined;
}

export function lastName(source: BareSource, { from, to }: Span): string | undefined {
  const { tokens, partner } = source;
  const pending = [to - 1];
  for (const index of pending) {
    if (index < from) {
      break;
    }
    const text = textAt(tokens, index);
    if (tokens[index]?.kind === IDENTIFIER) {
      return text;
    }
    if (text === ')') {
      pending.push(partnerAt(source, index) - 1);
    } else if (text === '(') {
      pending.push(index - 1);
    } else {
      return undefined;
    }
  }
  return undefined;
}

export function stringNames(source: BareSource): Set<string> {
  const { tokens } = source;
  const names = new Set<string>();
  for (const [index, { text }] of tokens.entries()) {
    if (text !== 'String') {
      continue;
    }
    const next = tokens[index + 1];
    const label = textAt(tokens, index - 1) === ':' ? tokens[index - 2] : undefined;
    if (next?.kind === IDENTIFIER) {
      names.add(next.text);
    } else if (label?.kind === IDENTIFIER) {
      names.add(label.text);
    }
  }
  return names;
}

export function startOfStatement(source: BareSource, from: number): number {
  const { tokens, opener } = source;
  const level = openerAt(source, from);
  const lower = level + 1;
  const stop = tokens
    .slice(lower, from)
    .findLastIndex(
      (token, offset) =>
        opener[lower + offset] === level && (token.text === ';' || token.text === '}'),
    );
  return stop === -1 ? lower : lower + stop + 1;
}

export function endOfCondition(source: BareSource, from: number): number {
  const { tokens, opener, partner } = source;
  const level = openerAt(source, from);
  const found = tokens
    .slice(from)
    .findIndex(
      (token, offset) =>
        from + offset === partner[level] ||
        (opener[from + offset] === level && (token.text === ';' || token.text === '{')),
    );
  return found === -1 ? tokens.length : from + found;
}
