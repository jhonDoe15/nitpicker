import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { isFunctionNode } from '../analysis/constant-resolution.mts';
import { importedCalleeName } from '../analysis/subprocess-calls.mts';
import { ancestorsOf, isNode, variableNamed } from '../typed/node-views.mts';
import { unwrapOf } from '../typed/syntax-views.mts';
import {
  CONTAINMENT_WRAPPERS,
  INSIDE,
  leavesWhenOutside,
  proves,
  type Check,
  type ContainmentScope,
} from './containment/containment-tests.mts';
import { callsThrowingGuard } from './containment/guard-calls.mts';

export { CONTAINMENT_WRAPPERS, type ContainmentScope } from './containment/containment-tests.mts';

type Node = TSESTree.Node;
const EXITS = new Set<string>([
  'ReturnStatement',
  'ThrowStatement',
  'ContinueStatement',
  'BreakStatement',
]);

const REALPATHS = new Set(['realpath', 'realpathSync']);

function isRealpath(scope: ContainmentScope, call: TSESTree.CallExpression): boolean {
  return REALPATHS.has(importedCalleeName(call.callee, scope.fs) ?? '');
}

function isPureValue(scope: ContainmentScope, node: Node | null): boolean {
  const value = node?.type === AST_NODE_TYPES.AwaitExpression ? node.argument : node;
  if (value?.type !== AST_NODE_TYPES.CallExpression) {
    return value?.type === AST_NODE_TYPES.Identifier || value?.type === AST_NODE_TYPES.Literal;
  }
  const derives =
    isRealpath(scope, value) || importedCalleeName(value.callee, scope.pathModule) !== undefined;
  return derives && value.arguments.every((argument) => isPureValue(scope, argument));
}

function onlyDerivesPaths(scope: ContainmentScope, statement: Node): boolean {
  return (
    statement.type === AST_NODE_TYPES.VariableDeclaration &&
    statement.declarations.every(({ init }) => isPureValue(scope, init))
  );
}

function isCheckedOnceResolved(
  scope: ContainmentScope,
  sink: TSESTree.CallExpression,
  argument: Node,
): boolean {
  if (!isRealpath(scope, sink) || sink.arguments[0] !== argument) {
    return false;
  }
  const value = sink.parent.type === AST_NODE_TYPES.AwaitExpression ? sink.parent : sink;
  const declarator = value.parent;
  if (
    declarator?.type !== AST_NODE_TYPES.VariableDeclarator ||
    declarator.id.type !== AST_NODE_TYPES.Identifier ||
    declarator.parent.kind !== 'const' ||
    declarator.parent.declarations.length !== 1
  ) {
    return false;
  }
  const variable = variableNamed(scope.sourceCode, declarator.id);
  const statements = statementsIn(declarator.parent.parent);
  if (variable === undefined || statements === undefined) {
    return false;
  }
  const later = statements.slice(statements.indexOf(declarator.parent) + 1);
  const guard = later.find((statement) => !onlyDerivesPaths(scope, statement));
  return guard !== undefined && exitsWhenOutside({ ...scope, variable }, guard);
}

function exitsWhenOutside(check: Check, statement: Node): boolean {
  return leavesWhenOutside(check, statement, EXITS) || callsThrowingGuard(check, statement);
}

function checksBefore(check: Check, statements: readonly Node[], child: Node): boolean {
  const earlier = statements.slice(0, Math.max(statements.indexOf(child), 0));
  return earlier.some((statement) => exitsWhenOutside(check, statement));
}

function isNodeList(value: unknown): value is Node[] {
  return Array.isArray(value) && value.every(isNode);
}

function statementsIn(node: Node): Node[] | undefined {
  const statements: unknown =
    node.type === AST_NODE_TYPES.SwitchCase ? node.consequent : Reflect.get(node, 'body');
  return isNodeList(statements) ? statements : undefined;
}

function guards(check: Check, node: Node, child: Node): boolean {
  if (node.type === AST_NODE_TYPES.IfStatement && node.consequent === child) {
    return proves(check, node.test, INSIDE);
  }
  const statements = statementsIn(node);
  return statements !== undefined && checksBefore(check, statements, child);
}

export function isContained(
  scope: ContainmentScope,
  sink: TSESTree.CallExpression,
  argument: Node,
): boolean {
  if (isCheckedOnceResolved(scope, sink, argument)) {
    return true;
  }
  const target = unwrapOf(argument, CONTAINMENT_WRAPPERS);
  const variable =
    target.type === AST_NODE_TYPES.Identifier ? variableNamed(scope.sourceCode, target) : undefined;
  if (variable === undefined) {
    return false;
  }
  const path = [sink, ...ancestorsOf(sink)];
  const ownerIndex = path.findIndex(isFunctionNode);
  const within = ownerIndex === -1 ? path : path.slice(0, ownerIndex + 1);
  const check = { ...scope, variable };
  return within.some((node, index) => {
    const child = within[index - 1];
    return child !== undefined && guards(check, node, child);
  });
}
