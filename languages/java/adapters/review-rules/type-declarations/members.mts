import { textAt } from '../../reuse/source/jvm-members.mts';
import { between, forward, splitTopLevel } from '../max-value-sums/source/source-file.mts';
import type { Token } from '../../reuse/jvm-reuse-types.mts';
import type { BareSource, Span } from '../max-value-sums/sum-types.mts';
import { MODIFIERS, fieldsOf } from './member-fields.mts';
import type { FieldDecl, MethodDecl, TypeKind } from './types.mts';

const CLASS = 'class';
const INTERFACE = 'interface';
const RECORD = 'record';
const SYNCHRONIZED = 'synchronized';
const RETURN = 'return';
const CALL_OFFSET = 3;
const TYPE_KINDS = new Map<string, TypeKind>([
  [CLASS, CLASS],
  [INTERFACE, INTERFACE],
  ['enum', 'enum'],
  [RECORD, RECORD],
]);

export type Member =
  | { readonly kind: 'method'; readonly method: MethodDecl; readonly end: number }
  | { readonly kind: 'field'; readonly fields: readonly FieldDecl[]; readonly end: number }
  | {
      readonly kind: 'type';
      readonly typeKind: TypeKind;
      readonly keyword: number;
      readonly body: Span;
      readonly end: number;
    }
  | { readonly kind: 'other'; readonly end: number };

function annotationEnd(source: BareSource, at: number): number | undefined {
  const { tokens, partner } = source;
  if (textAt(tokens, at) !== '@' || textAt(tokens, at + 1) === INTERFACE) {
    return undefined;
  }
  const nameEnd =
    between(at + 2, tokens.length).find((k) => (k - at) % 2 === 0 && textAt(tokens, k) !== '.') ??
    tokens.length;
  return textAt(tokens, nameEnd) === '(' ? Number(source.partner[nameEnd]) + 1 : nameEnd;
}

function skipAnnotations(source: BareSource, from: number): number {
  const steps = [from];
  for (const at of steps) {
    const next = annotationEnd(source, at);
    if (next === undefined) {
      return at;
    }
    steps.push(next);
  }
  return from;
}

function typeKindAt(tokens: readonly Token[], index: number): TypeKind | undefined {
  const text = textAt(tokens, index);
  const named = textAt(tokens, index - 1) !== '.' && tokens[index + 1]?.kind === 'identifier';
  const record = text !== RECORD || ['(', '<'].includes(textAt(tokens, index + 2));
  return named && record ? TYPE_KINDS.get(text) : undefined;
}

function unwrapped(source: BareSource, body: Span): Span {
  const { tokens, partner } = source;
  const open = body.from + 1;
  const block = Number(source.partner[open]) + 1;
  const guarded =
    textAt(tokens, body.from) === SYNCHRONIZED &&
    textAt(tokens, open) === '(' &&
    textAt(tokens, block) === '{' &&
    Number(source.partner[block]) === body.to - 1;
  return guarded ? { from: block + 1, to: body.to - 1 } : body;
}

function passesOn(
  source: BareSource,
  { open, params, end }: { open: number; params: readonly string[]; end: number },
): boolean {
  const { tokens } = source;
  if (textAt(tokens, open) !== '(' || Number(source.partner[open]) !== end - 2) {
    return false;
  }
  const args = splitTopLevel(source, { from: open + 1, to: Number(source.partner[open]) });
  return (
    textAt(tokens, end - 1) === ';' &&
    args.length === params.length &&
    args.every(({ from, to }, at) => to === from + 1 && textAt(tokens, from) === params[at])
  );
}

function forwardTarget(
  source: BareSource,
  { name, params, body: whole }: { name: string; params: readonly string[]; body: Span },
): string | undefined {
  const body = unwrapped(source, whole);
  const texts = source.tokens.slice(body.from, body.to).map(({ text }) => text);
  const skipped = texts[0] === RETURN ? 1 : 0;
  const start = skipped + (texts[skipped] === 'this' ? 2 : 0);
  const open = body.from + start + CALL_OFFSET;
  const forwarded =
    texts[start + 1] === '.' &&
    texts[start + 2] === name &&
    passesOn(source, { open, params, end: body.to });
  return forwarded ? texts[start] : undefined;
}

const NOT_CALLS = new Set([
  'if',
  'for',
  'while',
  'switch',
  'catch',
  RETURN,
  'throw',
  'super',
  'this',
  'assert',
  'try',
]);

function isImplicitCall(tokens: readonly Token[], at: number): boolean {
  const token = tokens[at];
  return (
    token?.kind === 'identifier' &&
    textAt(tokens, at + 1) === '(' &&
    !NOT_CALLS.has(token.text) &&
    !['.', 'new', '::'].includes(textAt(tokens, at - 1))
  );
}

function dependsOnCaller(
  tokens: readonly Token[],
  { body, params }: { body: Span; params: readonly string[] },
): boolean {
  const own = new Set(['this', 'super', ...params]);
  return between(body.from, body.to).some(
    (at) => own.has(textAt(tokens, at)) || isImplicitCall(tokens, at),
  );
}

function firstTop(source: BareSource, from: number, stops: readonly string[]): number {
  for (const { index } of forward(source, from)) {
    if (stops.includes(textAt(source.tokens, index))) {
      return index;
    }
  }
  return source.tokens.length;
}

function typeNameOf(tokens: readonly Token[], span: Span, names: readonly Token[]): string {
  const shaped = tokens.slice(span.from, span.to).some(({ text }) => text === '<' || text === '[');
  return shaped || names.length < 2 ? '?' : String(names.at(-2)?.text);
}

function methodOf(source: BareSource, { from, open }: { from: number; open: number }): MethodDecl {
  const { tokens, partner } = source;
  const parts = splitTopLevel(source, { from: open + 1, to: Number(source.partner[open]) })
    .map((part) => ({
      part,
      names: tokens.slice(part.from, part.to).filter(({ kind }) => kind === 'identifier'),
    }))
    .filter(({ names }) => names.length >= 2);
  const params = parts.map(({ names }) => String(names.at(-1)?.text));
  const paramTypes = parts.map(({ part, names }) => typeNameOf(tokens, part, names));
  const after = firstTop(source, Number(source.partner[open]) + 1, ['{', ';']);
  const body: Span | undefined =
    textAt(tokens, after) === '{'
      ? { from: after + 1, to: Number(source.partner[after]) }
      : undefined;
  const name = textAt(tokens, open - 1);
  return {
    name,
    params,
    paramTypes,
    selfContained: body !== undefined && !dependsOnCaller(tokens, { body, params }),
    forwardsTo: body === undefined ? undefined : forwardTarget(source, { name, params, body }),
    modifiers: new Set(
      tokens.slice(from, open - 1).flatMap(({ text }) => (MODIFIERS.has(text) ? [text] : [])),
    ),
  };
}

function typeMember(
  source: BareSource,
  { keyword, typeKind }: { keyword: number; typeKind: TypeKind },
): Member {
  const { tokens, partner } = source;
  const open = firstTop(source, keyword, ['{']);
  const close = partner[open] ?? open;
  return { kind: 'type', typeKind, keyword, body: { from: open + 1, to: close }, end: close + 1 };
}

function endsHeader(text: string, assigned: boolean): boolean {
  return text === ';' || (text === '{' && !assigned);
}

function scanHeader(
  source: BareSource,
  start: number,
): { end: number; paren: number; type: Member | undefined } {
  const { tokens } = source;
  let paren = -1;
  let assigned = false;
  for (const { index } of forward(source, start)) {
    const text = textAt(tokens, index);
    if (endsHeader(text, assigned)) {
      return { end: index, paren, type: undefined };
    }
    const typeKind = assigned ? undefined : typeKindAt(tokens, index);
    if (typeKind !== undefined) {
      return { end: index, paren, type: typeMember(source, { keyword: index, typeKind }) };
    }
    assigned ||= text === '=';
    paren = text === '(' && paren === -1 && !assigned ? index : paren;
  }
  return { end: tokens.length, paren, type: undefined };
}

export function memberAt(source: BareSource, from: number): Member {
  const { tokens, partner } = source;
  const start = skipAnnotations(source, from);
  const { end: index, paren, type } = scanHeader(source, start);
  if (type !== undefined) {
    return type;
  }
  const bodyEnd = textAt(tokens, index) === '{' ? Number(source.partner[index]) + 1 : index + 1;
  if (paren > start) {
    return { kind: 'method', method: methodOf(source, { from: start, open: paren }), end: bodyEnd };
  }
  const generated = tokens.slice(from, start).some(({ text }) => text === 'Delegate');
  const fields =
    paren === -1 && index > start ? fieldsOf(source, { from: start, end: index, generated }) : [];
  return fields.length === 0
    ? { kind: 'other', end: bodyEnd }
    : { kind: 'field', fields, end: bodyEnd };
}
