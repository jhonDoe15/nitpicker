import { textAt } from '../../../reuse/source/jvm-members.mts';
import { partnerAt } from './positions.mts';
import { forward, splitTopLevel, topLevelIndexes } from './walk.mts';
import { tokenizeJvm } from '../../../reuse/source/tokens/jvm-tokens.mts';
import type { Token } from '../../../reuse/jvm-reuse-types.mts';
import type { BareSource, Frame, OpenFrame, Param, SourceFile, Span } from '../sum-types.mts';

const CLOSERS = new Map([
  ['(', ')'],
  ['[', ']'],
  ['{', '}'],
]);
const NOT_FUNCTIONS = new Set([
  'if',
  'for',
  'while',
  'switch',
  'catch',
  'synchronized',
  'try',
  'return',
  'new',
  'throw',
  'else',
  'do',
  'when',
  'super',
  'this',
  'assert',
  'case',
]);
const CLOSERS_ONLY = new Set([')', ']', '}']);
const BEFORE_DECLARED_NAME = new Set(['>', ']', ')', '}', ';', '{']);
const STOPS_SIGNATURE = new Set(['fun', 'val', 'var', 'class', 'object', '}', ';']);
const CONTINUING = new Set([
  '+',
  '-',
  '*',
  '/',
  '%',
  '&&',
  '||',
  '?:',
  '.',
  '?.',
  '(',
  ',',
  '=',
  '->',
  '&',
  '|',
]);

export { angleStep, backward, between, forward, splitTopLevel } from './walk.mts';

function innermost(stack: readonly number[]): number {
  return stack.at(-1) ?? -1;
}

function closeBracket(
  index: number,
  stack: number[],
  { partner, opener }: { partner: Int32Array; opener: Int32Array },
): void {
  const open = stack.pop();
  if (open !== undefined) {
    partner[open] = index;
    partner[index] = open;
    opener[index] = innermost(stack);
  }
}

function structureOf(tokens: readonly Token[]): { partner: Int32Array; opener: Int32Array } {
  const partner = new Int32Array(tokens.length).fill(-1);
  const opener = new Int32Array(tokens.length).fill(-1);
  const stack: number[] = [];
  for (const [index, { text, kind }] of tokens.entries()) {
    opener[index] = innermost(stack);
    if (kind === 'operator' && CLOSERS.has(text)) {
      stack.push(index);
    } else if (kind === 'operator' && CLOSERS_ONLY.has(text)) {
      closeBracket(index, stack, { partner, opener });
    }
  }
  return { partner, opener };
}

export function startsNewLine(tokens: readonly Token[], index: number): boolean {
  const token = tokens[index];
  const previous = tokens[index - 1];
  return (
    index > 0 &&
    token !== undefined &&
    previous !== undefined &&
    token.line > previous.line &&
    !CONTINUING.has(previous.text)
  );
}

function javaParam(tokens: readonly Token[], segment: Span): Param | undefined {
  const names = tokens.slice(segment.from, segment.to).filter(({ kind }) => kind === 'identifier');
  const declared = names.slice(1).at(-1);
  return declared === undefined ? undefined : { name: declared.text };
}

function topLevelColon(source: BareSource, segment: Span): number {
  const found = [...topLevelIndexes(source, segment)].find(
    (index) => textAt(source.tokens, index) === ':',
  );
  return found ?? -1;
}

function kotlinParam(source: BareSource, segment: Span): Param | undefined {
  const { tokens } = source;
  const colon = topLevelColon(source, segment);
  if (colon <= segment.from || tokens[colon - 1]?.kind !== 'identifier') {
    return undefined;
  }
  const assign = tokens.findIndex(
    (token, index) => index > colon && index < segment.to && token.text === '=',
  );
  return {
    name: textAt(tokens, colon - 1),
    ...(assign === -1 ? {} : { defaultValue: { from: assign + 1, to: segment.to } }),
  };
}

function paramsOf(
  source: BareSource,
  { open, kotlin }: { open: number; kotlin: boolean },
): Param[] {
  const { tokens } = source;
  return splitTopLevel(source, { from: open + 1, to: partnerAt(source, open) }).flatMap(
    (segment) => {
      const param = kotlin ? kotlinParam(source, segment) : javaParam(tokens, segment);
      return param === undefined ? [] : [param];
    },
  );
}

function isDeclaredName(tokens: readonly Token[], index: number): boolean {
  const before = tokens[index - 1];
  const name = tokens[index];
  return (
    before !== undefined &&
    (before.kind === 'identifier' || BEFORE_DECLARED_NAME.has(before.text)) &&
    before.text !== 'new' &&
    name?.kind === 'identifier' &&
    !NOT_FUNCTIONS.has(name.text)
  );
}

function javaFrame(source: BareSource, index: number): OpenFrame | undefined {
  const { tokens } = source;
  if (!isDeclaredName(tokens, index)) {
    return undefined;
  }
  const close = partnerAt(source, index + 1);
  const body = tokens.findIndex((token, at) => at > close && ['{', ';', '='].includes(token.text));
  return tokens[body]?.text === '{' && partnerAt(source, body) > body
    ? { open: index + 1, body: { from: body + 1, to: partnerAt(source, body) } }
    : undefined;
}

function expressionEnd(source: BareSource, from: number): number {
  const { tokens } = source;
  let last = from;
  for (const { index, end, group } of forward(source, from)) {
    if (!group && ((index > from && startsNewLine(tokens, index)) || tokens[index]?.text === '}')) {
      return index;
    }
    last = end;
  }
  return last;
}

function kotlinBody(source: BareSource, close: number): Span | undefined {
  for (const { index } of forward(source, close + 1)) {
    const text = textAt(source.tokens, index);
    if (text === '{' && partnerAt(source, index) > index) {
      return { from: index + 1, to: partnerAt(source, index) };
    }
    if (text === '=') {
      return { from: index + 1, to: expressionEnd(source, index + 1) };
    }
    if (STOPS_SIGNATURE.has(text)) {
      return undefined;
    }
  }
  return undefined;
}

function kotlinFrame(source: BareSource, index: number): OpenFrame | undefined {
  const { tokens } = source;
  const open = tokens.findIndex((token, at) => at > index && token.text === '(');
  const closing = partnerAt(source, open);
  const body = open === -1 || closing < 0 ? undefined : kotlinBody(source, closing);
  return body === undefined || tokens[open - 1]?.kind !== 'identifier' ? undefined : { open, body };
}

function kotlinDeclarationFrame(source: BareSource, index: number): OpenFrame | undefined {
  const { tokens } = source;
  const declaresFunction = tokens[index]?.text === 'fun' && tokens[index + 1]?.text !== 'interface';
  return declaresFunction ? kotlinFrame(source, index) : undefined;
}

function frameFor(source: BareSource, index: number): OpenFrame | undefined {
  const { tokens, kotlin } = source;
  if (kotlin) {
    return kotlinDeclarationFrame(source, index);
  }
  return tokens[index + 1]?.text === '(' && partnerAt(source, index + 1) > 0
    ? javaFrame(source, index)
    : undefined;
}

function framesOf(source: BareSource): Frame[] {
  const { tokens, kotlin } = source;
  return Array.from(tokens.keys()).flatMap((index) => {
    const frame = frameFor(source, index);
    return frame === undefined
      ? []
      : [
          {
            ...frame,
            name: textAt(tokens, frame.open - 1),
            params: paramsOf(source, { open: frame.open, kotlin }),
          },
        ];
  });
}

export function parseSource(
  text: string,
  { file, kotlin }: { file: string; kotlin: boolean },
): SourceFile {
  const tokens = tokenizeJvm(text, { kotlin });
  const { partner, opener } = structureOf(tokens);
  const source = { file, kotlin, tokens, partner, opener };
  return { ...source, frames: [...framesOf(source)] };
}

export function frameAt(source: SourceFile, index: number): Frame | undefined {
  return source.frames.findLast(
    ({ open, body }) =>
      index > open && index < body.to && (index >= body.from || index < partnerAt(source, open)),
  );
}
