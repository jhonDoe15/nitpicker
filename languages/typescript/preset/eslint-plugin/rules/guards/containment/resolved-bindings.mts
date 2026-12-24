import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { variableNamed } from '../../typed/node-views.mts';
import { isExit } from './checked-statements.mts';
import type { ContainmentScope } from './containment-tests.mts';

const { DefinitionType } = TSESLint.Scope;

type Bound = {
  readonly variable: TSESLint.Scope.Variable;
  readonly statement: TSESTree.VariableDeclaration | TSESTree.TryStatement;
};

function boundByConstant(scope: ContainmentScope, value: TSESTree.Node): Bound | undefined {
  const declarator = value.parent;
  if (
    declarator?.type !== AST_NODE_TYPES.VariableDeclarator ||
    declarator.id.type !== AST_NODE_TYPES.Identifier ||
    declarator.parent.kind !== 'const' ||
    declarator.parent.declarations.length !== 1
  ) {
    return undefined;
  }
  const variable = variableNamed(scope.sourceCode, declarator.id);
  return variable && { variable, statement: declarator.parent };
}

function leavingTry(assignment: TSESTree.Node): TSESTree.TryStatement | undefined {
  const block = assignment.parent?.parent;
  if (
    assignment.parent?.type !== AST_NODE_TYPES.ExpressionStatement ||
    block?.type !== AST_NODE_TYPES.BlockStatement ||
    block.body.at(-1) !== assignment.parent ||
    block.parent.type !== AST_NODE_TYPES.TryStatement
  ) {
    return undefined;
  }
  const statement = block.parent;
  const leaves = isExit(statement.handler?.body.body.at(-1));
  return statement.block === block && statement.finalizer === null && leaves
    ? statement
    : undefined;
}

function isUnsetBefore(
  { defs: [definition, ...others] }: TSESLint.Scope.Variable,
  statement: TSESTree.TryStatement,
): boolean {
  return (
    others.length === 0 &&
    definition?.type === DefinitionType.Variable &&
    definition.node.init === null &&
    definition.parent.parent === statement.parent
  );
}

function boundByTry(scope: ContainmentScope, value: TSESTree.Node): Bound | undefined {
  const assignment = value.parent;
  if (
    assignment?.type !== AST_NODE_TYPES.AssignmentExpression ||
    assignment.operator !== '=' ||
    assignment.left.type !== AST_NODE_TYPES.Identifier
  ) {
    return undefined;
  }
  const { left } = assignment;
  const statement = leavingTry(assignment);
  const variable = variableNamed(scope.sourceCode, left);
  if (statement === undefined || variable === undefined || !isUnsetBefore(variable, statement)) {
    return undefined;
  }
  const readsLater = variable.references.every(
    (reference) =>
      reference.identifier === left ||
      (!reference.isWrite() && reference.identifier.range[0] >= statement.range[1]),
  );
  return readsLater ? { variable, statement } : undefined;
}

export function boundOnce(
  scope: ContainmentScope,
  call: TSESTree.CallExpression,
): Bound | undefined {
  const value = call.parent.type === AST_NODE_TYPES.AwaitExpression ? call.parent : call;
  return boundByConstant(scope, value) ?? boundByTry(scope, value);
}
