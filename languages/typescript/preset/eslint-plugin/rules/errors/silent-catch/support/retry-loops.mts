import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { subtree, unwrap } from './names.mts';
import { variableOf } from './scope.mts';
import type { SourceCode } from '../../../typed/node-views.mts';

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

type Flag = { readonly target: TSESTree.Identifier; readonly value: boolean };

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
    ? { target: left, value: right.value }
    : undefined;
}

function waitsFor(node: TSESTree.Node, flag: Flag): boolean {
  return isNamed(node, flag.target.name) && isNegated(node) === flag.value;
}

function isWholeCondition(header: TSESTree.Node, flag: Flag): boolean {
  const value = unwrap(header);
  const operand =
    value.type === AST_NODE_TYPES.UnaryExpression && value.operator === '!'
      ? unwrap(value.argument)
      : value;
  return waitsFor(operand, flag);
}

function isReadAfter(sourceCode: SourceCode, round: TSESTree.Node, flag: Flag): boolean {
  const read = variableOf(sourceCode, flag.target)?.references.some(
    (reference) => reference.isRead() && reference.identifier.range[0] > round.range[1],
  );
  return read === true;
}

function gaveUpShows(sourceCode: SourceCode, header: TSESTree.Node, flag: Flag): boolean {
  if (isWholeCondition(header, flag)) {
    return true;
  }
  const round = header.parent;
  const waits = subtree(header).some((node) => waitsFor(node, flag));
  return round !== undefined && waits && isReadAfter(sourceCode, round, flag);
}

export function retriesUntilFlagFlips(
  sourceCode: SourceCode,
  clause: TSESTree.CatchClause,
): boolean {
  const flag = flagSet(clause.parent.block.body.at(-1));
  const header = headerOf(clause.parent);
  if (flag === undefined || header === undefined) {
    return false;
  }
  const leaves = subtree(clause).some(
    (node) =>
      node.type === AST_NODE_TYPES.BreakStatement || node.type === AST_NODE_TYPES.ReturnStatement,
  );
  return !leaves && gaveUpShows(sourceCode, header, flag);
}
