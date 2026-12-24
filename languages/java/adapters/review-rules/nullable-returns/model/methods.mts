import { textAt } from '../../../reuse/source/jvm-members.mts';
import { partnerAt } from '../../hidden-fields/own-regions.mts';
import { between, splitTopLevel } from '../../max-value-sums/source/source-file.mts';
import { walkWhile } from './walk.mts';
import type { Frame, SourceFile } from '../../max-value-sums/sum-types.mts';
import type { Token } from '../../../reuse/jvm-reuse-types.mts';

export type MethodInfo = {
  readonly name: string;
  readonly arity: number;
  readonly returnType: string;
  readonly frame: Frame;
  readonly annotations: readonly string[];
  readonly varargs: boolean;
};

export const MODIFIERS: ReadonlySet<string> = new Set(
  'public protected private static final abstract synchronized native default strictfp'.split(' '),
);
export const NOT_TYPES: ReadonlySet<string> = new Set([
  'return',
  'else',
  'new',
  'throw',
  'case',
  'var',
  'instanceof',
]);
const BOUNDARIES = new Set([';', '{', '}']);
const STATEMENT_ENDS = new Set(['{', ';']);
const PAREN_DEPTHS: ReadonlyMap<string, number> = new Map(Object.entries({ '(': 1, ')': -1 }));

function methodHeader(tokens: readonly Token[], nameIndex: number): Token[] {
  const from = walkWhile(nameIndex, -1, (at) => at > 0 && !BOUNDARIES.has(textAt(tokens, at - 1)));
  return tokens.slice(from, nameIndex);
}

function annotationsOf(header: readonly Token[]): string[] {
  return header.flatMap((token, index) =>
    header[index - 1]?.text === '@' && token.kind === 'identifier' ? [token.text] : [],
  );
}

function typeWords(header: readonly Token[]): string[] {
  let depth = 0;
  return header.flatMap(({ text }, index) => {
    const skipped = header[index - 1]?.text === '@' || text === '@' || depth > 0 || text === '(';
    depth += PAREN_DEPTHS.get(text) ?? 0;
    return skipped || MODIFIERS.has(text) || text === ')' ? [] : [text];
  });
}

function returnTypeOf(header: readonly Token[]): string {
  const kept = typeWords(header);
  const generic = kept[0] === '<' ? kept.indexOf('>') : -1;
  return kept.slice(generic + 1).join('');
}

function methodOf(source: SourceFile, frame: Frame): MethodInfo | undefined {
  const { tokens } = source;
  const header = methodHeader(tokens, frame.open - 1);
  const returnType = returnTypeOf(header);
  if (returnType === '') {
    return undefined;
  }
  const close = partnerAt(source, frame.open);
  return {
    name: frame.name,
    arity: frame.params.length,
    returnType,
    frame,
    annotations: annotationsOf(header),
    varargs: tokens.slice(frame.open, close).some(({ text }) => text === '...'),
  };
}

function endsType(token: Token | undefined): boolean {
  if (token === undefined || NOT_TYPES.has(token.text)) {
    return false;
  }
  return token.kind === 'identifier' || token.text === '>' || token.text === ']';
}

function looksDeclared(source: SourceFile, index: number): boolean {
  const { tokens } = source;
  return (
    tokens[index]?.kind === 'identifier' &&
    textAt(tokens, index + 1) === '(' &&
    partnerAt(source, index + 1) > 0 &&
    endsType(tokens[index - 1])
  );
}

function endsWithSemicolon(tokens: readonly Token[], close: number): boolean {
  const end = walkWhile(
    close + 1,
    1,
    (at) => at > 0 && at < tokens.length && !STATEMENT_ENDS.has(textAt(tokens, at)),
  );
  return textAt(tokens, end) === ';';
}

function declaredWithoutBody(source: SourceFile, index: number): boolean {
  const { tokens } = source;
  return (
    looksDeclared(source, index) &&
    !methodHeader(tokens, index).some(({ text }) => text === '=' || text === 'new') &&
    endsWithSemicolon(tokens, partnerAt(source, index + 1))
  );
}

function bodilessMethod(source: SourceFile, index: number): MethodInfo {
  const { tokens } = source;
  const close = partnerAt(source, index + 1);
  const params = splitTopLevel(source, { from: index + 2, to: close }).map((span) => ({
    name: textAt(tokens, span.to - 1),
  }));
  const frame = {
    open: index + 1,
    body: { from: close + 1, to: close + 1 },
    name: textAt(tokens, index),
    params,
  };
  const header = methodHeader(tokens, index);
  return {
    name: frame.name,
    arity: params.length,
    returnType: returnTypeOf(header),
    frame,
    annotations: annotationsOf(header),
    varargs: tokens.slice(index + 1, close).some(({ text }) => text === '...'),
  };
}

function bodilessMethods(source: SourceFile, open: number): MethodInfo[] {
  const { opener } = source;
  return between(open + 1, partnerAt(source, open))
    .filter((index) => opener[index] === open && declaredWithoutBody(source, index))
    .map((index) => bodilessMethod(source, index))
    .filter((method) => method.returnType !== '');
}

export function methodsOf(source: SourceFile, open: number): MethodInfo[] {
  const framed = source.frames
    .filter((frame) => source.opener[frame.open - 1] === open)
    .flatMap((frame) => methodOf(source, frame) ?? []);
  return [...framed, ...bodilessMethods(source, open)];
}
