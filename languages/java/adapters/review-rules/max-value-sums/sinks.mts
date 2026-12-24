import { textAt } from '../../reuse/source/jvm-members.mts';
import { openerAt } from './source/positions.mts';
import { between } from './source/source-file.mts';
import type { SourceFile, Span } from './sum-types.mts';

const COMPARISONS: ReadonlySet<string | undefined> = new Set(['<', '>', '<=', '>=', '==', '!=']);

export function isComparison(text: string | undefined): boolean {
  return COMPARISONS.has(text);
}

const RANGES: ReadonlySet<string | undefined> = new Set(['until', '..', '..<', 'downTo']);
const SINK_CALLS = new Set([
  'min',
  'max',
  'minOf',
  'maxOf',
  'get',
  'set',
  'subList',
  'substring',
  'charAt',
  'copyOf',
  'copyOfRange',
  'limit',
  'skip',
  'take',
  'drop',
  'repeat',
  'allocate',
  'ensureCapacity',
  'setLength',
  'sliceArray',
  'nCopies',
  'arrayOfNulls',
  'ArrayList',
  'StringBuilder',
  'ByteArray',
  'IntArray',
  'CharArray',
]);

function isSinkArgument(source: SourceFile, { from, to }: Span): boolean {
  const { tokens } = source;
  const before = textAt(tokens, from - 1);
  const after = textAt(tokens, to);
  const open = openerAt(source, from);
  const argument = (before === '(' || before === ',') && (after === ')' || after === ',');
  return (
    argument &&
    open >= 0 &&
    textAt(tokens, open) === '(' &&
    SINK_CALLS.has(textAt(tokens, open - 1))
  );
}

export function usedAsBound(source: SourceFile, span: Span): boolean {
  const before = textAt(source.tokens, span.from - 1);
  const after = textAt(source.tokens, span.to);
  const compared = [before, after].some((text) => isComparison(text) || RANGES.has(text));
  const indexed = before === '[' && after === ']';
  return compared || indexed || isSinkArgument(source, span);
}

export function usedLater(
  source: SourceFile,
  { name, from, to }: { name: string; from: number; to: number },
): boolean {
  const { tokens } = source;
  return between(from, to).some((index) => {
    const member = tokens[index - 1]?.text === '.' && tokens[index - 2]?.text !== 'this';
    const assigned = tokens[index + 1]?.text === '=';
    return (
      tokens[index]?.text === name &&
      !member &&
      !assigned &&
      usedAsBound(source, { from: index, to: index + 1 })
    );
  });
}

const OPENERS = new Set(['(', '[', '{']);
const CLOSERS = new Set([')', ']', '}']);

function depthChange(text: string): number {
  if (OPENERS.has(text)) {
    return 1;
  }
  return CLOSERS.has(text) ? -1 : 0;
}

export function joinsText(source: SourceFile, { from, to }: Span): boolean {
  let depth = 0;
  return source.tokens.slice(from, to).some(({ kind, text }) => {
    depth += depthChange(text);
    return depth === 0 && kind === 'string';
  });
}
