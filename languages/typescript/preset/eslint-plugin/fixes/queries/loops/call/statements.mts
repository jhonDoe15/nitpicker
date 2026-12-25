import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { contains } from '../../../../rules/analysis/ancestry/ancestry.mts';

export type LoopCall = {
  readonly hoistBefore: TSESTree.Statement;
  readonly iterable: TSESTree.Expression;
  readonly item: TSESTree.Identifier;
  readonly body: TSESTree.Node;
  readonly range: TSESTree.Range;
  readonly statement: TSESTree.Statement;
  readonly sequential: boolean;
  readonly loop: TSESTree.ForOfStatement | undefined;
};

export function isStatementIn(node: TSESTree.Node): boolean {
  const { parent } = node;
  return (
    parent !== undefined &&
    (parent.type === AST_NODE_TYPES.BlockStatement || parent.type === AST_NODE_TYPES.Program) &&
    parent.body.some((statement) => statement === node)
  );
}

export function statementHolding(
  body: TSESTree.Node,
  call: TSESTree.Node,
): TSESTree.Statement | undefined {
  const statements = body.type === AST_NODE_TYPES.BlockStatement ? body.body : [body];
  return statements.find(
    (statement): statement is TSESTree.Statement =>
      contains(statement, call) && statement.type !== AST_NODE_TYPES.EmptyStatement,
  );
}
