import type { TSESLint } from '@typescript-eslint/utils';

export function typedSourceCode(value: unknown): Readonly<TSESLint.SourceCode> {
  if (!isTypedSourceCode(value)) {
    throw new TypeError('Expected a typescript-eslint source code.');
  }
  return value;
}

function isTypedSourceCode(value: unknown): value is Readonly<TSESLint.SourceCode> {
  return typeof value === 'object' && value instanceof Object && 'scopeManager' in value;
}
