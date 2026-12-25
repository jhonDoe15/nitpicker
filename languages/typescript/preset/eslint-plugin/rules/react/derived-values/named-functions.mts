import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type { SourceCode } from '../../typed/node-views.mts';
import { variableNamed } from '../../analysis/ancestry/ancestry.mts';
import { isCallback, type FunctionNode } from '../../typed/syntax-views.mts';
import { constFunctionOf } from '../react-effects.mts';
import { plainExpression } from '../module-values/fresh-values.mts';

export function functionOf(sourceCode: SourceCode, node: TSESTree.Node): FunctionNode | undefined {
  const plain = plainExpression(node);
  if (isCallback(plain)) {
    return plain;
  }
  if (plain.type !== AST_NODE_TYPES.Identifier) {
    return undefined;
  }
  const [definition, ...others] = variableNamed(sourceCode, plain)?.defs ?? [];
  return definition === undefined || others.length > 0 ? undefined : constFunctionOf(definition);
}
