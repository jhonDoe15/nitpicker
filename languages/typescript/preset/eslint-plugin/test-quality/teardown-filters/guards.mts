import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { ancestorsOf, contains } from '../../rules/analysis/ancestry/ancestry.mts';
import { bulkWrite } from './bulk-writes.mts';

function mentions(variable: TSESLint.Scope.Variable, node: TSESTree.Node): boolean {
  return variable.references.some((reference) => contains(node, reference.identifier));
}

function testOf(ancestor: TSESTree.Node): TSESTree.Node | undefined {
  if (
    ancestor.type === AST_NODE_TYPES.IfStatement ||
    ancestor.type === AST_NODE_TYPES.ConditionalExpression ||
    ancestor.type === AST_NODE_TYPES.WhileStatement
  ) {
    return ancestor.test;
  }
  return ancestor.type === AST_NODE_TYPES.LogicalExpression ? ancestor.left : undefined;
}

function onlyFilters(reference: TSESTree.Node, teardown: TSESTree.Node): boolean {
  const ancestors = ancestorsOf(reference);
  return ancestors
    .slice(0, ancestors.indexOf(teardown))
    .some(
      (ancestor) =>
        (ancestor.type === AST_NODE_TYPES.ObjectExpression &&
          ancestor.parent.type === AST_NODE_TYPES.VariableDeclarator) ||
        (ancestor.type === AST_NODE_TYPES.CallExpression && bulkWrite(ancestor) !== undefined),
    );
}

function usedBefore(
  variable: TSESLint.Scope.Variable,
  call: TSESTree.CallExpression,
  teardown: TSESTree.Node,
): boolean {
  return variable.references.some(
    ({ identifier }) =>
      contains(teardown, identifier) &&
      identifier.range[1] <= call.range[0] &&
      !onlyFilters(identifier, teardown),
  );
}

export function guarded(
  variable: TSESLint.Scope.Variable,
  call: TSESTree.CallExpression,
  teardown: TSESTree.Node,
): boolean {
  const ancestors = ancestorsOf(call);
  return (
    usedBefore(variable, call, teardown) ||
    ancestors.slice(0, ancestors.indexOf(teardown)).some((ancestor) => {
      const test = testOf(ancestor);
      return test !== undefined && !contains(test, call) && mentions(variable, test);
    })
  );
}
