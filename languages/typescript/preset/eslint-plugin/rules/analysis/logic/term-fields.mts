import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';

export type StatementComposite =
  | TSESTree.BlockStatement
  | TSESTree.IfStatement
  | TSESTree.ReturnStatement
  | TSESTree.ThrowStatement
  | TSESTree.ExpressionStatement;

export type Composite =
  | TSESTree.UnaryExpression
  | TSESTree.BinaryExpression
  | TSESTree.LogicalExpression
  | TSESTree.ConditionalExpression
  | TSESTree.MemberExpression
  | TSESTree.CallExpression
  | TSESTree.BlockStatement
  | TSESTree.IfStatement
  | TSESTree.ReturnStatement
  | TSESTree.ThrowStatement
  | TSESTree.ExpressionStatement;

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

export function fieldsOf(node: Composite): readonly unknown[] {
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
    case AST_NODE_TYPES.BlockStatement:
    case AST_NODE_TYPES.IfStatement:
    case AST_NODE_TYPES.ReturnStatement:
    case AST_NODE_TYPES.ThrowStatement:
    case AST_NODE_TYPES.ExpressionStatement: {
      return statementFields(node);
    }
  }
}
