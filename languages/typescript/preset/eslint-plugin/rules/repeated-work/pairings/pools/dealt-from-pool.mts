import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { calledMember } from '../../../collections/costly-forms/repeated-runs.mts';
import { ancestorsOf, type SourceCode } from '../../../typed/node-views.mts';
import { filterOf, isFixedTable, leaves } from '../filtered-lists.mts';

function rulesOutShorter(
  sourceCode: SourceCode,
  statement: TSESTree.Statement,
  [items, pool]: readonly [string, string],
): boolean {
  if (statement.type !== AST_NODE_TYPES.IfStatement || !leaves(statement.consequent)) {
    return false;
  }
  const { test } = statement;
  if (test.type !== AST_NODE_TYPES.BinaryExpression) {
    return false;
  }
  const sides = [sourceCode.getText(test.left), sourceCode.getText(test.right)];
  const [longer, shorter] = test.operator === '<' ? sides.toReversed() : sides;
  return (
    (test.operator === '>' || test.operator === '<') &&
    longer === `${items}.length` &&
    shorter === `${pool}.length`
  );
}

export function isDealtFromPool(
  sourceCode: SourceCode,
  items: TSESTree.Node,
  pool: TSESTree.Node,
): boolean {
  const filter = filterOf(sourceCode, pool);
  const member = filter === undefined ? undefined : calledMember(filter);
  if (member === undefined || !isFixedTable(sourceCode, member.object)) {
    return false;
  }
  if (isFixedTable(sourceCode, items) || filterOf(sourceCode, items) !== undefined) {
    return false;
  }
  const names = [sourceCode.getText(items), sourceCode.getText(pool)] as const;
  return ancestorsOf(items).some(
    (ancestor) =>
      ancestor.type === AST_NODE_TYPES.BlockStatement &&
      ancestor.body
        .filter((statement) => statement.range[1] <= items.range[0])
        .some((statement) => rulesOutShorter(sourceCode, statement, names)),
  );
}
