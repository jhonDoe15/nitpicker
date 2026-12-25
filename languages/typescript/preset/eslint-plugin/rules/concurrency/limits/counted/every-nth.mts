import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { memberName, type Context } from '../../../security/security-values.mts';
import { depthFirst, isIdentifierNamed, nodeChildren } from '../../../typed/node-views.mts';
import { countOf } from '../../collections/fixed-collections.mts';

export type Loop = { readonly list: string; readonly statement: TSESTree.Node };

const OPERATORS = { '=': new Set(['===', '==']), '!': new Set(['!==', '!=']) };

function counts(node: TSESTree.Node, name: string): boolean {
  if (node.type === AST_NODE_TYPES.UpdateExpression) {
    return node.operator === '++' && isIdentifierNamed(node.argument, name);
  }
  return (
    node.type === AST_NODE_TYPES.AssignmentExpression &&
    node.operator === '+=' &&
    isIdentifierNamed(node.left, name) &&
    node.right.type === AST_NODE_TYPES.Literal &&
    node.right.value === 1
  );
}

function isCounter(node: TSESTree.Node, { list, statement }: Loop): boolean {
  if (node.type === AST_NODE_TYPES.BinaryExpression) {
    return node.operator === '+' && isCounter(node.left, { list, statement });
  }
  if (node.type === AST_NODE_TYPES.MemberExpression) {
    return memberName(node) === 'length' && isIdentifierNamed(node.object, list);
  }
  return (
    node.type === AST_NODE_TYPES.Identifier &&
    [...depthFirst(statement, nodeChildren)].some((part) => counts(part, node.name))
  );
}

function isRemainder(context: Context, node: TSESTree.Node, loop: Loop): boolean {
  return (
    node.type === AST_NODE_TYPES.BinaryExpression &&
    node.operator === '%' &&
    isCounter(node.left, loop) &&
    countOf(context, node.right)
  );
}

export function isEveryNth(
  context: Context,
  node: TSESTree.Node,
  loop: Loop & { readonly sign: keyof typeof OPERATORS },
): boolean {
  return (
    node.type === AST_NODE_TYPES.BinaryExpression &&
    OPERATORS[loop.sign].has(node.operator) &&
    isRemainder(context, node.left, loop) &&
    countOf(context, node.right)
  );
}
