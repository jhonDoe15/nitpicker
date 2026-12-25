import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { calledMember } from '../../../collections/costly-forms/repeated-runs.mts';
import { endsByLeaving } from '../../../support/flow/guard-forms.mts';
import type { SourceCode } from '../../../typed/node-views.mts';
import { variableNamed } from '../../../analysis/ancestry/ancestry.mts';
import { filterOf, isFixedTable } from '../filtered-lists.mts';
import { statementsBefore } from '../guards/statements.mts';
import { mayChange, type Lists } from '../guards/unchanged-lists.mts';

function rulesOutShorter(
  sourceCode: SourceCode,
  statement: TSESTree.Statement,
  [items, pool]: readonly [string, string],
): boolean {
  if (statement.type !== AST_NODE_TYPES.IfStatement || !endsByLeaving(statement.consequent)) {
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

function variablesOf(
  sourceCode: SourceCode,
  [items, pool]: readonly [TSESTree.Node, TSESTree.Node],
): Lists | undefined {
  if (items.type !== AST_NODE_TYPES.Identifier || pool.type !== AST_NODE_TYPES.Identifier) {
    return undefined;
  }
  const first = variableNamed(sourceCode, items);
  const second = variableNamed(sourceCode, pool);
  return first === undefined || second === undefined ? undefined : [first, second];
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
  const lists = variablesOf(sourceCode, [items, pool]);
  return (
    lists !== undefined &&
    statementsBefore(items).some(
      (statement) => rulesOutShorter(sourceCode, statement, names) && !mayChange(lists, statement),
    )
  );
}
