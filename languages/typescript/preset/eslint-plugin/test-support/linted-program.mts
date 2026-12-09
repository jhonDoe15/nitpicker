import type { TSESLint, TSESTree } from '@typescript-eslint/utils';
import { Linter } from 'eslint';
import * as parser from '@typescript-eslint/parser';

function isProgram(value: unknown): value is TSESTree.Program {
  return typeof value === 'object' && value !== null && 'type' in value && value.type === 'Program';
}

export function programOf(code: string): TSESTree.Program {
  const captured: unknown[] = [];
  const messages = new Linter().verify(
    code,
    {
      files: ['**/*.ts'],
      languageOptions: { parser },
      plugins: {
        probe: {
          rules: { grab: { create: () => ({ 'Program:exit': (node) => captured.push(node) }) } },
        },
      },
      rules: { 'probe/grab': 'error' },
    },
    'probe.ts',
  );
  const [fatal] = messages.filter(({ fatal }) => fatal);
  if (fatal !== undefined) {
    throw new TypeError(fatal.message);
  }
  const [program] = captured;
  if (isProgram(program)) {
    return program;
  }
  throw new TypeError('The parser did not return a program.');
}

export function typedSourceCode(value: unknown): Readonly<TSESLint.SourceCode> {
  if (!isTypedSourceCode(value)) {
    throw new TypeError('Expected a typescript-eslint source code.');
  }
  return value;
}

function isTypedSourceCode(value: unknown): value is Readonly<TSESLint.SourceCode> {
  return typeof value === 'object' && value instanceof Object && 'scopeManager' in value;
}
