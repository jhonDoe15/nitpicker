import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type { TestedLoop } from '../../../loops/shapes/loop-shapes.mts';
import type { Context } from '../../../security/security-values.mts';
import { contains } from '../../../analysis/ancestry/ancestry.mts';
import { isEmptyValue } from '../built-clients.mts';
import { everyNode, namesReadBy } from './read-names.mts';

function growsFromItself(context: Context, assignment: TSESTree.AssignmentExpression): boolean {
  const { left, operator, right } = assignment;
  return (
    operator !== '=' ||
    (left.type === AST_NODE_TYPES.Identifier &&
      namesReadBy(context, right).some(({ name }) => name === left.name))
  );
}

export function decidesOutside(
  context: Context,
  handler: TSESTree.CatchClause,
  loop: TestedLoop,
): boolean {
  const set = new Set(
    everyNode(context, handler.body)
      .filter((node) => node.type === AST_NODE_TYPES.AssignmentExpression)
      .filter((node) => !(isEmptyValue(node.right) || growsFromItself(context, node)))
      .map(({ left }) => context.sourceCode.getText(left)),
  );
  return everyNode(context, loop).some(
    (node) =>
      !contains(handler, node) &&
      (node.type === AST_NODE_TYPES.Identifier || node.type === AST_NODE_TYPES.MemberExpression) &&
      set.has(context.sourceCode.getText(node)),
  );
}
