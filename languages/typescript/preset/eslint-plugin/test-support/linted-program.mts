import type { TSESTree } from '@typescript-eslint/utils';
import { Linter } from 'eslint';
import tseslint from 'typescript-eslint';

function isProgram(value: unknown): value is TSESTree.Program {
  return typeof value === 'object' && value !== null && 'type' in value && value.type === 'Program';
}

export function programOf(code: string): TSESTree.Program {
  const captured: unknown[] = [];
  const messages = new Linter().verify(
    code,
    {
      files: ['**/*.ts'],
      languageOptions: { parser: tseslint.parser },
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
