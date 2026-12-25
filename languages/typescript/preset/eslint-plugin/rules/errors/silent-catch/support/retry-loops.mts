import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { subtree } from './names.mts';

function isNegated(node: TSESTree.Node): boolean {
  return node.parent?.type === AST_NODE_TYPES.UnaryExpression && node.parent.operator === '!';
}

function isNamed(node: TSESTree.Node, name: string): boolean {
  return node.type === AST_NODE_TYPES.Identifier && node.name === name;
}

function headerOf(attempt: TSESTree.TryStatement): TSESTree.Node | undefined {
  const round = attempt.parent.parent;
  return round?.type === AST_NODE_TYPES.WhileStatement ||
    round?.type === AST_NODE_TYPES.DoWhileStatement ||
    round?.type === AST_NODE_TYPES.ForStatement
    ? (round.test ?? undefined)
    : undefined;
}

type Flag = { readonly name: string; readonly value: boolean };

function assigned(
  statement: TSESTree.Statement | undefined,
): TSESTree.AssignmentExpression | undefined {
  const set =
    statement?.type === AST_NODE_TYPES.ExpressionStatement ? statement.expression : undefined;
  return set?.type === AST_NODE_TYPES.AssignmentExpression && set.operator === '='
    ? set
    : undefined;
}

function flagSet(statement: TSESTree.Statement | undefined): Flag | undefined {
  const set = assigned(statement);
  if (set === undefined) {
    return undefined;
  }
  const { left, right } = set;
  return left.type === AST_NODE_TYPES.Identifier &&
    right.type === AST_NODE_TYPES.Literal &&
    typeof right.value === 'boolean'
    ? { name: left.name, value: right.value }
    : undefined;
}

export function retriesUntilFlagFlips(clause: TSESTree.CatchClause): boolean {
  const flag = flagSet(clause.parent.block.body.at(-1));
  const header = headerOf(clause.parent);
  if (flag === undefined || header === undefined) {
    return false;
  }
  const waits = subtree(header).some(
    (node) => isNamed(node, flag.name) && isNegated(node) === flag.value,
  );
  const leaves = subtree(clause).some(
    (node) =>
      node.type === AST_NODE_TYPES.BreakStatement || node.type === AST_NODE_TYPES.ReturnStatement,
  );
  return waits && !leaves;
}
