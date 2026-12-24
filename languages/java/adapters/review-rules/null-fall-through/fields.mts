import { textAt } from '../../reuse/source/jvm-members.mts';
import { openerAt, partnerAt } from '../hidden-fields/own-regions.mts';
import { frameAt } from '../max-value-sums/source/source-file.mts';
import type { Frame, SourceFile } from '../max-value-sums/sum-types.mts';
import type { Token } from '../../reuse/jvm-reuse-types.mts';
import { enclosingOpeners } from '../nullable-returns/declarations.mts';
import { newBefore } from '../nullable-returns/returns.mts';

const WRITERS = new Set([
  'append',
  'print',
  'println',
  'printf',
  'write',
  'add',
  'put',
  'log',
  'warn',
  'info',
  'error',
  'debug',
  'trace',
  'format',
]);
const NOT_TYPES = new Set(['return', 'else', 'new', 'throw', 'case', 'in', 'is', 'as']);

function isDeclaration(previous: Token): boolean {
  const typed = previous.kind === 'identifier' && !NOT_TYPES.has(previous.text);
  return typed || previous.text === '>' || previous.text === ']';
}

function declaredBefore(
  source: SourceFile,
  frame: Frame,
  { name, at }: { name: string; at: number },
): boolean {
  const { tokens } = source;
  return tokens
    .slice(frame.body.from - 1, at - 1)
    .some(
      (previous, offset) =>
        tokens[frame.body.from + offset]?.text === name && isDeclaration(previous),
    );
}

const TYPE_WORDS = new Set(['class', 'interface', 'enum', 'record', 'object']);
const NOT_NAMES = new Set(['instanceof', 'in', 'is', 'as']);
const HEADER_STARTS = new Set([';', '{', '}']);

function isTypeName(token: Token | undefined): boolean {
  return token?.kind === 'identifier' && !NOT_NAMES.has(token.text);
}

function opensObjectExpression(word: string, after: Token | undefined): boolean {
  return word === 'object' && (after?.text === ':' || after?.text === '{');
}

function declaresType({ tokens, kotlin }: SourceFile, at: number): boolean {
  const word = textAt(tokens, at);
  const before = textAt(tokens, at - 1);
  const after = tokens[at + 1];
  if (!TYPE_WORDS.has(word) || before === '.' || before === '(') {
    return false;
  }
  return isTypeName(after) || (kotlin && opensObjectExpression(word, after));
}

function opensTypeBody(source: SourceFile, open: number): boolean {
  const { tokens, partner } = source;
  const anonymous =
    tokens[open - 1]?.text === ')' && newBefore(tokens, partnerAt({ partner }, open - 1));
  const from = tokens.findLastIndex(({ text }, at) => at < open && HEADER_STARTS.has(text)) + 1;
  const header = tokens.slice(from, open);
  return anonymous || header.some((_, at) => declaresType(source, from + at));
}

function declaredInInitializer(source: SourceFile, use: { name: string; at: number }): boolean {
  const { tokens, opener } = source;
  const chain = enclosingOpeners(opener, use.at);
  const typeBody = chain.findIndex((open) => opensTypeBody(source, open));
  const blocks = new Set(typeBody < 0 ? chain : chain.slice(0, typeBody));
  return tokens
    .slice(0, Math.max(use.at - 1, 0))
    .some(
      (previous, index) =>
        tokens[index + 1]?.text === use.name &&
        blocks.has(openerAt({ opener }, index + 1)) &&
        isDeclaration(previous),
    );
}

export function isField(source: SourceFile, { name, at }: { name: string; at: number }): boolean {
  const { tokens } = source;
  if (tokens[at - 1]?.text === '.' && tokens[at - 2]?.text === 'this') {
    return true;
  }
  const frame = frameAt(source, at);
  if (frame === undefined) {
    return !declaredInInitializer(source, { name, at });
  }
  return !(
    frame.params.some((param) => param.name === name) || declaredBefore(source, frame, { name, at })
  );
}

export function initialises(calledNames: ReadonlySet<string>): boolean {
  return [...calledNames].some((name) => !WRITERS.has(name));
}
