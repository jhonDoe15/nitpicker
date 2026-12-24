import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { importedCalleeName } from '../../analysis/subprocess-calls.mts';
import { variableNamed } from '../../typed/node-views.mts';
import { outsideOperands, type Check, type ContainmentScope } from './containment-tests.mts';
import { expandsFully } from '../../../../../../../shared/traversal.mts';
import { exitsWhenOutside, statementsIn } from './checked-statements.mts';

type Node = TSESTree.Node;

const REALPATHS = new Set(['realpath', 'realpathSync']);

function realpathName(scope: ContainmentScope, call: TSESTree.CallExpression): string | undefined {
  const name = importedCalleeName(call.callee, scope.fs) ?? '';
  const awaited = call.parent.type === AST_NODE_TYPES.AwaitExpression;
  const resolves = REALPATHS.has(name) && call.arguments.length === 1;
  return resolves && (awaited || name.endsWith('Sync')) ? name : undefined;
}

function operandParts(value: Node): Node[] | undefined {
  if (value.type === AST_NODE_TYPES.Identifier || value.type === AST_NODE_TYPES.Literal) {
    return [];
  }
  if (value.type === AST_NODE_TYPES.AwaitExpression) {
    return [value.argument];
  }
  if (value.type === AST_NODE_TYPES.MemberExpression) {
    return value.computed ? undefined : [value.object];
  }
  return value.type === AST_NODE_TYPES.BinaryExpression && value.operator === '+'
    ? [value.left, value.right]
    : undefined;
}

function derivedParts(scope: ContainmentScope, call: TSESTree.CallExpression): Node[] | undefined {
  const derives =
    realpathName(scope, call) !== undefined ||
    importedCalleeName(call.callee, scope.pathModule) !== undefined;
  return derives ? call.arguments : undefined;
}

function pureParts(scope: ContainmentScope, value: Node): Node[] | undefined {
  return value.type === AST_NODE_TYPES.CallExpression
    ? derivedParts(scope, value)
    : operandParts(value);
}

function isPureValue(scope: ContainmentScope, node: Node): boolean {
  return expandsFully(node, (value) => pureParts(scope, value));
}

function onlyDerivesPaths(scope: ContainmentScope, statement: Node): boolean {
  return (
    statement.type === AST_NODE_TYPES.VariableDeclaration &&
    statement.declarations.every(
      ({ id, init }) =>
        id.type === AST_NODE_TYPES.Identifier && init !== null && isPureValue(scope, init),
    )
  );
}

function within(node: Node, outer: Node): boolean {
  return node.range[0] >= outer.range[0] && node.range[1] <= outer.range[1];
}

function isHandedOn(identifier: Node): boolean {
  const { parent } = identifier;
  return (
    parent?.type === AST_NODE_TYPES.CallExpression &&
    parent.arguments.some((argument) => argument === identifier)
  );
}

function usesBeforeKnownInside(check: Check, guard: Node): boolean {
  if (guard.type !== AST_NODE_TYPES.IfStatement) {
    return false;
  }
  const operands = outsideOperands(check, guard.test);
  const lastCheck = operands.findLastIndex(({ checks }) => checks);
  const early = operands.slice(0, lastCheck).filter(({ checks }) => !checks);
  return check.variable.references.some(
    ({ identifier }) =>
      early.some(({ node }) => within(identifier, node)) ||
      (within(identifier, guard.consequent) && isHandedOn(identifier)),
  );
}

function boundConstant(
  scope: ContainmentScope,
  sink: TSESTree.CallExpression,
):
  | {
      readonly variable: TSESLint.Scope.Variable;
      readonly declaration: TSESTree.VariableDeclaration;
    }
  | undefined {
  const value = sink.parent.type === AST_NODE_TYPES.AwaitExpression ? sink.parent : sink;
  const declarator = value.parent;
  if (
    declarator.type !== AST_NODE_TYPES.VariableDeclarator ||
    declarator.id.type !== AST_NODE_TYPES.Identifier ||
    declarator.parent.kind !== 'const' ||
    declarator.parent.declarations.length !== 1
  ) {
    return undefined;
  }
  const variable = variableNamed(scope.sourceCode, declarator.id);
  return variable && { variable, declaration: declarator.parent };
}

export function isCheckedOnceResolved(
  scope: ContainmentScope,
  sink: TSESTree.CallExpression,
  argument: Node,
): boolean {
  if (realpathName(scope, sink) === undefined || sink.arguments[0] !== argument) {
    return false;
  }
  const bound = boundConstant(scope, sink);
  const statements = bound && statementsIn(bound.declaration.parent);
  if (bound === undefined || statements === undefined) {
    return false;
  }
  const later = statements.slice(statements.indexOf(bound.declaration) + 1);
  const guard = later.find((statement) => !onlyDerivesPaths(scope, statement));
  if (guard === undefined) {
    return false;
  }
  const check = { ...scope, variable: bound.variable };
  return exitsWhenOutside(check, guard) && !usesBeforeKnownInside(check, guard);
}
