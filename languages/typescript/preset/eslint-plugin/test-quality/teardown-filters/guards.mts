import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { ancestorsOf, contains } from '../../rules/typed/node-views.mts';

const ASSERTIONS = new Set(['assert', 'expect', 'invariant']);

function mentions(variable: TSESLint.Scope.Variable, node: TSESTree.Node): boolean {
  return variable.references.some((reference) => contains(node, reference.identifier));
}

function testOf(ancestor: TSESTree.Node): TSESTree.Node | undefined {
  switch (ancestor.type) {
    case AST_NODE_TYPES.IfStatement:
    case AST_NODE_TYPES.ConditionalExpression:
    case AST_NODE_TYPES.WhileStatement:
      return ancestor.test;
    case AST_NODE_TYPES.LogicalExpression:
      return ancestor.left;
    default:
      return undefined;
  }
}

function leaves(consequent: TSESTree.Statement): boolean {
  const pending = [consequent];
  for (const statement of pending) {
    if (statement.type === AST_NODE_TYPES.BlockStatement) {
      pending.push(...statement.body);
    }
  }
  return pending.some(
    (statement) =>
      statement.type === AST_NODE_TYPES.ReturnStatement ||
      statement.type === AST_NODE_TYPES.ThrowStatement,
  );
}

function asserts(expression: TSESTree.Node): boolean {
  let node = expression;
  for (;;) {
    switch (node.type) {
      case AST_NODE_TYPES.AwaitExpression:
        node = node.argument;
        break;
      case AST_NODE_TYPES.MemberExpression:
        node = node.object;
        break;
      case AST_NODE_TYPES.CallExpression:
        node = node.callee;
        break;
      case AST_NODE_TYPES.Identifier:
        return ASSERTIONS.has(node.name);
      default:
        return false;
    }
  }
}

function checks(variable: TSESLint.Scope.Variable, statement: TSESTree.Statement): boolean {
  if (statement.type === AST_NODE_TYPES.IfStatement) {
    return mentions(variable, statement.test) && leaves(statement.consequent);
  }
  return (
    statement.type === AST_NODE_TYPES.ExpressionStatement &&
    asserts(statement.expression) &&
    mentions(variable, statement)
  );
}

export function guarded(
  variable: TSESLint.Scope.Variable,
  call: TSESTree.CallExpression,
  teardown: TSESTree.Node,
): boolean {
  for (const ancestor of ancestorsOf(call)) {
    if (ancestor === teardown) {
      return false;
    }
    const test = testOf(ancestor);
    if (test !== undefined && !contains(test, call) && mentions(variable, test)) {
      return true;
    }
    if (ancestor.type === AST_NODE_TYPES.BlockStatement) {
      const earlier = ancestor.body.filter((statement) => statement.range[1] <= call.range[0]);
      if (earlier.some((statement) => checks(variable, statement))) {
        return true;
      }
    }
  }
  return false;
}
