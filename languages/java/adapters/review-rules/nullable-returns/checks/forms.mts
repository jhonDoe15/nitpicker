import { textAt } from '../../../reuse/source/jvm-members.mts';
import { openerAt } from '../../hidden-fields/own-regions.mts';
import { copyingCall } from './copying.mts';
import type { SourceFile } from '../../max-value-sums/sum-types.mts';

export const BOXED: ReadonlySet<string> = new Set(
  'Integer Long Short Byte Character Boolean Double Float'.split(' '),
);
const ARITHMETIC = new Set(['-', '*', '/', '%', '<', '>', '<=', '>=', '++', '--']);
export const EQUALITY: ReadonlySet<string> = new Set(['==', '!=']);

function isNumber(source: SourceFile, index: number): boolean {
  return source.tokens[index]?.kind === 'number';
}

function isArithmetic(source: SourceFile, at: number): boolean {
  const { tokens } = source;
  const before = textAt(tokens, at - 1);
  const after = textAt(tokens, at + 1);
  return (
    ARITHMETIC.has(before) ||
    ARITHMETIC.has(after) ||
    (EQUALITY.has(after) && isNumber(source, at + 2)) ||
    ((before === '+' || after === '+') && (isNumber(source, at - 2) || isNumber(source, at + 2)))
  );
}

const KEYWORD_FORMS: ReadonlyMap<string, string> = new Map(
  Object.entries({ switch: 'switched on', synchronized: 'locked on' }),
);

function statementForm(source: SourceFile, at: number): string | undefined {
  const { tokens } = source;
  const before = textAt(tokens, at - 1);
  const open = openerAt(source, at);
  const keyword = textAt(tokens, open - 1);
  if (textAt(tokens, open) !== '(' || textAt(tokens, at + 1) !== ')') {
    return undefined;
  }
  if (before === ':' && keyword === 'for') {
    return 'iterated';
  }
  return before === '(' ? KEYWORD_FORMS.get(keyword) : undefined;
}

function isDereference({ tokens }: SourceFile, at: number): boolean {
  const after = textAt(tokens, at + 1);
  return after === '[' || (after === '.' && tokens[at + 2]?.kind === 'identifier');
}

function copiedForm(source: SourceFile, at: number): string | undefined {
  const copying = copyingCall(source, at);
  return copying === undefined
    ? undefined
    : `passed to \`${copying}(...)\`, which dereferences it,`;
}

export function useForm(source: SourceFile, at: number, type: string): string | undefined {
  if (isDereference(source, at)) {
    return 'dereferenced';
  }
  const unboxed = BOXED.has(type) && isArithmetic(source, at) ? 'unboxed' : undefined;
  return statementForm(source, at) ?? copiedForm(source, at) ?? unboxed;
}
