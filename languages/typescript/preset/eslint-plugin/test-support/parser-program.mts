import type { TSESTree } from '@typescript-eslint/utils';
import { parseForESLint } from '@typescript-eslint/parser';

function isProgram(value: unknown): value is TSESTree.Program {
  return (
    typeof value === 'object' &&
    value !== null &&
    'type' in value &&
    value.type === 'Program' &&
    'body' in value &&
    Array.isArray(value.body)
  );
}

export function programOf(code: string): TSESTree.Program {
  const result: unknown = parseForESLint(code);
  if (typeof result === 'object' && result !== null && 'ast' in result && isProgram(result.ast)) {
    return result.ast;
  }
  throw new TypeError('The parser did not return a program.');
}
