import { frameAt } from '../max-value-sums/source/source-file.mts';
import type { Frame, SourceFile } from '../max-value-sums/sum-types.mts';
import type { Token } from '../../reuse/jvm-reuse-types.mts';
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

function isDeclaration(tokens: readonly Token[], index: number): boolean {
  const previous = tokens[index - 1];
  if (previous === undefined) {
    return false;
  }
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
    .slice(frame.body.from, at)
    .some(({ text }, offset) => text === name && isDeclaration(tokens, frame.body.from + offset));
}

const TYPE_WORDS = new Set(['class', 'interface', 'enum', 'record', 'object']);
const NOT_NAMES = new Set(['instanceof', 'in', 'is', 'as']);
const HEADER_STARTS = new Set([';', '{', '}']);

function declaresType({ tokens, kotlin }: SourceFile, at: number): boolean {
  const word = tokens[at]?.text ?? '';
  const before = tokens[at - 1]?.text ?? '';
  const after = tokens[at + 1];
  if (!TYPE_WORDS.has(word) || before === '.' || before === '(') {
    return false;
  }
  const named = after?.kind === 'identifier' && !NOT_NAMES.has(after.text);
  return named || (kotlin && word === 'object' && (after?.text === ':' || after?.text === '{'));
}

function opensTypeBody(source: SourceFile, open: number): boolean {
  const { tokens, partner } = source;
  const anonymous = tokens[open - 1]?.text === ')' && newBefore(tokens, partner[open - 1] ?? 0);
  const from = tokens.findLastIndex(({ text }, at) => at < open && HEADER_STARTS.has(text)) + 1;
  const header = tokens.slice(from, open);
  return anonymous || header.some((_, at) => declaresType(source, from + at));
}

function declaredInInitializer(source: SourceFile, use: { name: string; at: number }): boolean {
  const { tokens, opener } = source;
  const blocks = new Set<number>();
  for (
    let open = opener[use.at] ?? -1;
    open >= 0 && !opensTypeBody(source, open);
    open = opener[open] ?? -1
  ) {
    blocks.add(open);
  }
  return tokens
    .slice(0, use.at)
    .some(
      ({ text }, index) =>
        text === use.name && blocks.has(opener[index] ?? -1) && isDeclaration(tokens, index),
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
