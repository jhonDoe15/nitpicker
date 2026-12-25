import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { variableNamed } from '../../analysis/ancestry/ancestry.mts';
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

function tryEndingWith(assignment: TSESTree.Node): TSESTree.TryStatement | undefined {
  const statement = assignment.parent;
  const block = statement?.parent;
  return block?.type === AST_NODE_TYPES.BlockStatement &&
    block.body.at(-1) === statement &&
    block.parent.type === AST_NODE_TYPES.TryStatement &&
    block.parent.block === block
    ? block.parent
    : undefined;
}

function leavingTry(assignment: TSESTree.Node): TSESTree.TryStatement | undefined {
  const statement = tryEndingWith(assignment);
  const leaves = isExit(statement?.handler?.body.body.at(-1));
  return statement?.finalizer === null && leaves ? statement : undefined;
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

function readsOnlyAfter(
  { references }: TSESLint.Scope.Variable,
  target: TSESTree.Identifier,
  statement: TSESTree.TryStatement,
): boolean {
  return references.every(
    (reference) =>
      reference.identifier === target ||
      (!reference.isWrite() && reference.identifier.range[0] >= statement.range[1]),
  );
}

function assignedName(value: TSESTree.Node): TSESTree.Identifier | undefined {
  const { parent } = value;
  return parent?.type === AST_NODE_TYPES.AssignmentExpression &&
    parent.operator === '=' &&
    parent.left.type === AST_NODE_TYPES.Identifier
    ? parent.left
    : undefined;
}

function boundByTry(scope: ContainmentScope, value: TSESTree.Node): Bound | undefined {
  const target = assignedName(value);
  if (target === undefined) {
    return undefined;
  }
  const variable = variableNamed(scope.sourceCode, target);
  const statement = leavingTry(target.parent);
  if (variable === undefined || statement === undefined) {
    return undefined;
  }
  return isUnsetBefore(variable, statement) && readsOnlyAfter(variable, target, statement)
    ? { variable, statement }
    : undefined;
}

export function boundOnce(
  scope: ContainmentScope,
  call: TSESTree.CallExpression,
): Bound | undefined {
  const value = call.parent.type === AST_NODE_TYPES.AwaitExpression ? call.parent : call;
  return boundByConstant(scope, value) ?? boundByTry(scope, value);
}
