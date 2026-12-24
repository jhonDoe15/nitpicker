import { textAt } from '../../../reuse/source/jvm-members.mts';
import { enclosingOpeners } from '../../nullable-returns/declarations.mts';
import type { Token } from '../../../reuse/jvm-reuse-types.mts';
import type { BareSource } from '../../max-value-sums/sum-types.mts';

const NUMERIC_TYPES = new Set([
  'int',
  'long',
  'short',
  'byte',
  'double',
  'float',
  'boolean',
  'Integer',
  'Long',
  'Short',
  'Byte',
  'Double',
  'Float',
  'Boolean',
  'Int',
]);
const OWNER_OFFSET = 3;
const DIAGNOSTIC_NAME = /(?:Exception|Error)$/u;
const DIAGNOSTIC_CALLS = new Set(['warn', 'error', 'info', 'debug', 'trace', 'fail']);
const DIAGNOSTIC_OWNERS = /^(?:log|logger|LOG|LOGGER|Assert|Assertions|Preconditions)$/u;
const DIAGNOSTIC_FUNCTIONS = new Set(['require', 'check', 'error', 'checkNotNull']);

function kotlinTypedName(tokens: BareSource['tokens'], index: number): string | undefined {
  const typed = tokens[index]?.kind === 'identifier' && textAt(tokens, index + 1) === ':';
  return typed && NUMERIC_TYPES.has(textAt(tokens, index + 2)) ? textAt(tokens, index) : undefined;
}

function javaTypedName(tokens: BareSource['tokens'], index: number): string | undefined {
  const next = tokens[index + 1];
  const declared = NUMERIC_TYPES.has(textAt(tokens, index)) && next?.kind === 'identifier';
  return declared ? next.text : undefined;
}

function typedName(
  { tokens, kotlin }: Pick<BareSource, 'tokens' | 'kotlin'>,
  index: number,
): string | undefined {
  return kotlin ? kotlinTypedName(tokens, index) : javaTypedName(tokens, index);
}

export function numericNames(source: Pick<BareSource, 'tokens' | 'kotlin'>): Set<string> {
  const names = new Set<string>();
  for (const index of source.tokens.keys()) {
    const name = typedName(source, index);
    if (name !== undefined) {
      names.add(name);
    }
  }
  return names;
}

function isDiagnosticOpener(tokens: readonly Token[], open: number): boolean {
  const callee = tokens[open - 1];
  if (callee?.kind !== 'identifier') {
    return false;
  }
  return (
    DIAGNOSTIC_NAME.test(callee.text) ||
    DIAGNOSTIC_FUNCTIONS.has(callee.text) ||
    (DIAGNOSTIC_CALLS.has(callee.text) &&
      DIAGNOSTIC_OWNERS.test(textAt(tokens, open - OWNER_OFFSET)))
  );
}

export function isDiagnosticText(
  { tokens, opener }: Pick<BareSource, 'tokens' | 'opener'>,
  index: number,
): boolean {
  return enclosingOpeners(opener, index).some(
    (open) => open >= 0 && tokens[open]?.text === '(' && isDiagnosticOpener(tokens, open),
  );
}
