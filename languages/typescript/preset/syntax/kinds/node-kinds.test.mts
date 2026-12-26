import * as parser from '@typescript-eslint/parser';
import type { TSESLint, TSESTree } from '@typescript-eslint/utils';
import { Linter, type Rule } from 'eslint';
import { describe, expect, it } from 'vitest';
import { hasKind } from './node-kinds.mts';
import { typedSourceCode } from '../../eslint-plugin/test-support/linted-program.mts';

function probed<Found>(code: string, read: (sourceCode: Readonly<TSESLint.SourceCode>) => Found[]) {
  const found: Found[] = [];
  const grab: Rule.RuleModule = {
    create: (context) => ({
      Program: () => {
        found.push(...read(typedSourceCode(context.sourceCode)));
      },
    }),
  };
  new Linter().verify(
    code,
    {
      files: ['**/*.ts'],
      languageOptions: { parser },
      plugins: { probe: { rules: { grab } } },
      rules: { 'probe/grab': 'error' },
    },
    'probe.ts',
  );
  return found;
}

function firstStatement(code: string): TSESTree.Node | undefined {
  return probed(code, ({ ast }) => ast.body.slice(0, 1)).at(0);
}

describe('node kinds', () => {
  it('tells the kind of a node and treats a missing one as no kind', () => {
    const statement: TSESTree.Node | undefined = firstStatement('one;');

    expect([
      hasKind(statement, 'ExpressionStatement'),
      hasKind(statement, 'ReturnStatement'),
      hasKind(undefined, 'ExpressionStatement'),
    ]).toEqual([true, false, false]);
  });
});
