import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { memberName, type Context } from '../../../security/security-values.mts';
import { isIdentifierNamed, nodeChildren } from '../../../typed/node-views.mts';
import { depthFirst } from '../../../../../../../../shared/traversal.mts';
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

function added(node: TSESTree.Node): TSESTree.Node {
  let first = node;
  const terms = [node];
  for (const term of terms) {
    first = term;
    if (term.type === AST_NODE_TYPES.BinaryExpression && term.operator === '+') {
      terms.push(term.left);
    }
  }
  return first;
}

function isCounter(node: TSESTree.Node, { list, statement }: Loop): boolean {
  const counter = added(node);
  if (counter.type === AST_NODE_TYPES.MemberExpression) {
    return memberName(counter) === 'length' && isIdentifierNamed(counter.object, list);
  }
  return (
    counter.type === AST_NODE_TYPES.Identifier &&
    [...depthFirst(statement, nodeChildren)].some((part) => counts(part, counter.name))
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
