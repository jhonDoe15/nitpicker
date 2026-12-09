import * as parser from '@typescript-eslint/parser';
import type { TSESLint, TSESTree } from '@typescript-eslint/utils';
import { Linter, type Rule } from 'eslint';
import { describe, expect, it } from 'vitest';
import { hasDefinitionKind, hasKind, isVariableDefinition } from './node-kinds.mts';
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

function definitionsOf(code: string): TSESLint.Scope.Definition[] {
  return probed(code, ({ scopeManager }) =>
    (scopeManager?.scopes ?? [])
      .flatMap((scope) => scope.variables)
      .flatMap((variable) => variable.defs),
  );
}

function firstStatement(code: string): TSESTree.Node | undefined {
  return probed(code, ({ ast }) => ast.body.slice(0, 1)).at(0);
}

describe('node and definition kinds', () => {
  const [constant, declared] = definitionsOf('const one = 1; function two() {}');

  it('tells the kind of a definition and treats a missing one as no kind', () => {
    expect([
      hasDefinitionKind(constant, 'Variable'),
      hasDefinitionKind(constant, 'FunctionName'),
      hasDefinitionKind(declared, 'FunctionName'),
      hasDefinitionKind(undefined, 'Variable'),
    ]).toEqual([true, false, true, false]);
  });

  it('tells a variable definition and treats a missing one as none', () => {
    expect([
      isVariableDefinition(constant),
      isVariableDefinition(declared),
      isVariableDefinition(undefined),
    ]).toEqual([true, false, false]);
  });

  it('tells the kind of a node and treats a missing one as no kind', () => {
    const statement: TSESTree.Node | undefined = firstStatement('one;');

    expect([
      hasKind(statement, 'ExpressionStatement'),
      hasKind(statement, 'ReturnStatement'),
      hasKind(undefined, 'ExpressionStatement'),
    ]).toEqual([true, false, false]);
  });
});
