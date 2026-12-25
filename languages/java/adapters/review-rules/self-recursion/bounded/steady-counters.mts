import { textAt } from '../../../reuse/source/jvm-members.mts';
import { openerAt, partnerAt } from '../../max-value-sums/source/positions.mts';
import type { Frame, SourceFile } from '../../max-value-sums/sum-types.mts';

const WRITE = /^(?:(?:[-+*/%&|^]|<<|>>>?)?=(?!=)|\+\+|--|->)/u;
const WRITE_TOKENS = 4;
const STEPS = new Set(['++', '--']);
const ARGUMENT_STARTS = new Set(['(', ',']);
const BINDERS = new Set(['val', 'var', 'for']);
const LAMBDA_PARTS = new Set([',', ':', '(', ')', '<', '>', '?', '.', '*']);
const BEFORE_VALUES = new Set([
  'return',
  'throw',
  'case',
  'else',
  'do',
  'yield',
  'assert',
  'in',
  'is',
  'when',
]);

function isWritten(source: SourceFile, index: number): boolean {
  const { tokens, kotlin } = source;
  const before = textAt(tokens, index - 1);
  const after = tokens
    .slice(index + 1, index + 1 + WRITE_TOKENS)
    .map(({ text }) => text)
    .join('');
  const isArgument = kotlin && textAt(tokens, index + 1) === '=' && ARGUMENT_STARTS.has(before);
  return !isArgument && (WRITE.test(after) || STEPS.has(before));
}

function isLambdaParameter(source: SourceFile, index: number, opener: number): boolean {
  const { tokens } = source;
  if (textAt(tokens, opener) === '(') {
    return textAt(tokens, partnerAt(source, opener) + 1) === '->';
  }
  const arrow = tokens.findIndex(({ text }, at) => at > index && text === '->');
  return (
    arrow >= 0 &&
    tokens
      .slice(opener + 1, arrow)
      .every(({ kind, text }) => kind === 'identifier' || LAMBDA_PARTS.has(text))
  );
}

function isTyped({ tokens, kotlin }: SourceFile, index: number): boolean {
  return (
    !kotlin &&
    tokens[index - 1]?.kind === 'identifier' &&
    !BEFORE_VALUES.has(textAt(tokens, index - 1))
  );
}

function isBound({ tokens, kotlin }: SourceFile, index: number, opener: number): boolean {
  const isListed = kotlin && textAt(tokens, opener) === '(';
  return (
    BINDERS.has(textAt(tokens, index - 1)) || (isListed && BINDERS.has(textAt(tokens, opener - 1)))
  );
}

function isDeclared(source: SourceFile, index: number): boolean {
  const opener = openerAt(source, index);
  return (
    isTyped(source, index) ||
    isBound(source, index, opener) ||
    isLambdaParameter(source, index, opener)
  );
}

export function isSteady(source: SourceFile, { body }: Frame, counter: string): boolean {
  return !source.tokens.slice(body.from, body.to).some(({ text }, offset) => {
    const index = body.from + offset;
    return (
      text === counter &&
      textAt(source.tokens, index - 1) !== '.' &&
      (isWritten(source, index) || isDeclared(source, index))
    );
  });
}
