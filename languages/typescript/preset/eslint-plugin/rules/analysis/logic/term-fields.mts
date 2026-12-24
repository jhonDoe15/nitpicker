import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';

const STATEMENT_TYPES = [
  AST_NODE_TYPES.BlockStatement,
  AST_NODE_TYPES.IfStatement,
  AST_NODE_TYPES.ReturnStatement,
  AST_NODE_TYPES.ThrowStatement,
  AST_NODE_TYPES.ExpressionStatement,
] as const;
const STATEMENTS = new Set<string>(STATEMENT_TYPES);

export type StatementComposite = Extract<
  TSESTree.Node,
  { readonly type: (typeof STATEMENT_TYPES)[number] }
>;

type ExpressionComposite =
  | TSESTree.UnaryExpression
  | TSESTree.BinaryExpression
  | TSESTree.LogicalExpression
  | TSESTree.ConditionalExpression
  | TSESTree.MemberExpression
  | TSESTree.CallExpression;

export type Composite = ExpressionComposite | StatementComposite;

export function isStatementComposite(node: Composite): node is StatementComposite {
  return STATEMENTS.has(node.type);
}

function statementFields(node: StatementComposite): readonly unknown[] {
  switch (node.type) {
    case AST_NODE_TYPES.ReturnStatement:
    case AST_NODE_TYPES.ThrowStatement: {
      return [node.argument];
    }
    case AST_NODE_TYPES.IfStatement: {
      return [node.test, node.consequent, node.alternate];
    }
    case AST_NODE_TYPES.BlockStatement: {
      return node.body;
    }
    case AST_NODE_TYPES.ExpressionStatement: {
      return [node.expression];
    }
  }
}

function expressionFields(node: ExpressionComposite): readonly unknown[] {
  switch (node.type) {
    case AST_NODE_TYPES.UnaryExpression: {
      return [node.argument];
    }
    case AST_NODE_TYPES.BinaryExpression:
    case AST_NODE_TYPES.LogicalExpression: {
      return [node.left, node.right];
    }
    case AST_NODE_TYPES.ConditionalExpression: {
      return [node.test, node.consequent, node.alternate];
    }
    case AST_NODE_TYPES.MemberExpression: {
      return node.computed ? [node.object, node.property] : [node.object];
    }
    case AST_NODE_TYPES.CallExpression: {
      return [node.callee, ...node.arguments];
    }
  }
}

export function fieldsOf(node: Composite): readonly unknown[] {
  return isStatementComposite(node) ? statementFields(node) : expressionFields(node);
}
