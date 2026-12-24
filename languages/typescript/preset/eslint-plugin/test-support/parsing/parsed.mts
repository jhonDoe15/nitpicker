import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { Linter } from 'eslint';
import * as parser from '@typescript-eslint/parser';
import { ruleModule } from '../rule-tester.mts';

export function parsedNodes(code: string): TSESTree.Node[] {
  const nodes: TSESTree.Node[] = [];
  const probe: TSESLint.RuleModule<never> = {
    meta: { type: 'problem', schema: [], messages: {} },
    create: () => ({ '*': (node: TSESTree.Node) => void nodes.push(node) }),
  };
  new Linter({ configType: 'flat' }).verify(code, [
    {
      plugins: { local: { rules: { probe: ruleModule(probe) } } },
      languageOptions: { parser },
      rules: { 'local/probe': 'error' },
    },
  ]);
  return nodes;
}

export function parsedProgram(code: string): TSESTree.Program {
  const [program] = parsedNodes(code);
  if (program?.type !== AST_NODE_TYPES.Program) {
    throw new TypeError(`Not a program: ${code}`);
  }
  return program;
}

export function parsedExpression(code: string): TSESTree.Expression {
  const [statement] = parsedProgram(`(${code});`).body;
  if (statement?.type !== AST_NODE_TYPES.ExpressionStatement) {
    throw new TypeError(`Not an expression: ${code}`);
  }
  return statement.expression;
}
