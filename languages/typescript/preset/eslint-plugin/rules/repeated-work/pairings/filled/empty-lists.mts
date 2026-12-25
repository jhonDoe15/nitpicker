import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type { SourceCode } from '../../../typed/node-views.mts';
import { unwrapped } from '../../../typed/syntax-views.mts';
import { listNamed } from '../guards/list-lengths.mts';
import type { Variable } from '../guards/unchanged-lists.mts';

function isEmptyArray(value: TSESTree.Node): boolean {
  return value.type === AST_NODE_TYPES.ArrayExpression && value.elements.length === 0;
}

export function emptyDeclaration({ defs }: Variable): TSESTree.VariableDeclarator | undefined {
  const [definition, ...others] = defs;
  const declarator = definition?.node;
  const isEmpty =
    others.length === 0 &&
    declarator?.type === AST_NODE_TYPES.VariableDeclarator &&
    declarator.init !== null &&
    isEmptyArray(unwrapped(declarator.init));
  return isEmpty ? declarator : undefined;
}

export function startsEmpty(sourceCode: SourceCode, node: TSESTree.Node): boolean {
  const list = listNamed(sourceCode, node);
  return list !== undefined && emptyDeclaration(list) !== undefined;
}
