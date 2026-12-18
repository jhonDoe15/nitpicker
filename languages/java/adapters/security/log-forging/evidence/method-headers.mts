import { captured } from './captures.mts';
import { blanked } from '../../../reporting/source-facts/java-model.mts';
import { matchingClose } from '../../../../../../shared/source-text/brackets/matching-close.mts';

export type Parameter = {
  readonly name: string;
  readonly type: string;
  readonly text: string;
  readonly raw: string;
  readonly annotations: readonly string[];
};

export type Declaration = {
  readonly name: string;
  readonly open: number;
  readonly bodyStart: number;
  readonly bodyEnd: number;
  readonly annotations: readonly string[];
  readonly returns: string;
  readonly parameters: readonly Parameter[];
};

export type CallSite = { readonly name: string; readonly open: number };

export type SourceView = {
  readonly source: string;
  readonly clean: string;
  readonly starts: readonly number[];
  readonly declarations: readonly Declaration[];
  readonly calls: readonly CallSite[];
};

const CANDIDATE = /\b([A-Za-z_$][\w$]*)\s*\(/gu;
const KEYWORDS = new Set(
  'if for while switch catch synchronized try return new throw when super this'.split(' '),
);
const BEFORE_JAVA_NAME = /(?:[\w$>\]?]\s+|[>\]]\s*)$/u;
const BEFORE_KOTLIN_NAME = /\bfun\s+(?:<[^>]*>\s*)?(?:[\w$.]+\.)?$/u;
const NOT_A_TYPE = /\b(?:new|return|throw|else|case|yield|await)\s+$/u;
const AFTER_HEADER = /^\s*(?:throws\b[^;{}]*|:[^;{}=]*)?(\{|=(?!=))/u;
const EXPRESSION_BODY_END = /[\n;]/u;
const ANNOTATION_NAME = /@\s*(?:[\w$]+\.)*([\w$]+)/gu;
const ANNOTATION = /@\s*[\w$.]+(?:\s*\((?:[^()]|\([^()]*\))*\))?/gu;
const MODIFIERS = /\b(?:final|vararg|val|var)\b/gu;
const IDENTIFIER = /[A-Za-z_$][\w$]*/gu;
const KOTLIN_FUNCTION = /\bfun\s+(?:<[^>]*>\s*)?[\w$.]+\s*\(/u;
const NAME_LOOKBACK = 200;
const HEADER_LOOKAHEAD = 400;
const OPENERS = '<([{';
const CLOSERS = '>)]}';

function annotationsIn(text: string): string[] {
  return [...text.matchAll(ANNOTATION_NAME)].map((match) => captured(match, 1));
}

export function closeOf(text: string, open: number, pair = '()'): number {
  const close = matchingClose(text, open, pair);
  return close === -1 ? text.length : close;
}

function depthStep(text: string, index: number): number {
  const character = text.charAt(index);
  if (OPENERS.includes(character)) {
    return 1;
  }
  const arrow = character === '>' && (text[index - 1] === '-' || text[index - 1] === '=');
  return CLOSERS.includes(character) && !arrow ? -1 : 0;
}

export function splitTopLevel(text: string): string[] {
  const parts: string[] = [];
  let depth = 0;
  let start = 0;
  for (const [index, character] of Array.from(text).entries()) {
    depth += depthStep(text, index);
    if (character === ',' && depth === 0) {
      parts.push(text.slice(start, index));
      start = index + 1;
    }
  }
  return [...parts, text.slice(start)].filter((part) => part.trim() !== '');
}

function parameterName(plain: string, colon: number): string | undefined {
  const words = (colon === -1 ? plain : plain.slice(0, colon)).match(IDENTIFIER) ?? [];
  return colon === -1 ? words.at(-1) : words[0];
}

function parameterOf(raw: string): Parameter | undefined {
  const plain = raw.replaceAll(ANNOTATION, ' ').replaceAll(MODIFIERS, ' ');
  const colon = plain.indexOf(':');
  const name = parameterName(plain, colon);
  if (name === undefined) {
    return undefined;
  }
  const text = colon === -1 ? plain.slice(0, plain.lastIndexOf(name)) : plain.slice(colon + 1);
  const type =
    text
      .replace(/<[\s\S]*$/u, '')
      .match(IDENTIFIER)
      ?.at(-1) ?? '';
  return { name, type, text, raw, annotations: annotationsIn(raw) };
}

function bodyEndOf(clean: string, start: number, brace: boolean): number {
  if (brace) {
    return closeOf(clean, start, '{}');
  }
  const end = clean.slice(start).search(EXPRESSION_BODY_END);
  return end === -1 ? clean.length : start + end;
}

function isDeclarationName(clean: string, index: number, kotlin: boolean): boolean {
  const before = clean.slice(Math.max(0, index - NAME_LOOKBACK), index);
  if (kotlin) {
    return BEFORE_KOTLIN_NAME.test(before);
  }
  return (
    BEFORE_JAVA_NAME.test(before) && !NOT_A_TYPE.test(before) && !before.trimEnd().endsWith('.')
  );
}

function declarationAt(clean: string, name: string, open: number): Declaration | undefined {
  const close = closeOf(clean, open);
  const after = AFTER_HEADER.exec(clean.slice(close + 1, close + HEADER_LOOKAHEAD));
  if (after === null) {
    return undefined;
  }
  const bodyStart = close + after.index + after[0].length;
  const before = clean.slice(0, open);
  const start = Math.max(before.lastIndexOf(';'), before.lastIndexOf('{'), before.lastIndexOf('}'));
  const prefix = clean.slice(start + 1, open);
  return {
    name,
    open,
    bodyStart,
    bodyEnd: bodyEndOf(clean, bodyStart, after[1] === '{'),
    annotations: annotationsIn(prefix),
    returns: `${prefix.replaceAll(ANNOTATION, ' ')} ${clean.slice(close + 1, bodyStart)}`,
    parameters: splitTopLevel(clean.slice(open + 1, close)).flatMap(
      (part) => parameterOf(part) ?? [],
    ),
  };
}

function lineStarts(text: string): number[] {
  return [0, ...[...text.matchAll(/\n/gu)].map((match) => match.index + 1)];
}

export function sourceView(source: string): SourceView {
  const clean = blanked(source);
  const kotlin = KOTLIN_FUNCTION.test(clean);
  const declarations: Declaration[] = [];
  const calls: CallSite[] = [];
  for (const match of clean.matchAll(CANDIDATE)) {
    const name = captured(match, 1);
    const open = match.index + match[0].length - 1;
    if (KEYWORDS.has(name)) {
      continue;
    }
    const declared = isDeclarationName(clean, match.index, kotlin)
      ? declarationAt(clean, name, open)
      : undefined;
    if (declared === undefined) {
      calls.push({ name, open });
    } else {
      declarations.push(declared);
    }
  }
  return { source, clean, starts: lineStarts(clean), declarations, calls };
}

export function declarationHolding(view: SourceView, offset: number): Declaration | undefined {
  return view.declarations
    .filter((declaration) => declaration.bodyStart <= offset && offset <= declaration.bodyEnd)
    .at(-1);
}

export function declarationOver(
  view: SourceView,
  name: string,
  [start, end]: readonly [number, number],
): Declaration | undefined {
  return view.declarations
    .filter((declaration) => declaration.name === name)
    .filter((declaration) => declaration.bodyStart < end && start <= declaration.bodyEnd)
    .at(-1);
}
