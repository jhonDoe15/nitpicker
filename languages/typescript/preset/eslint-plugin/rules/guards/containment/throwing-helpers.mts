import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { isFunctionNode } from '../../analysis/constant-resolution.mts';
import { variableNamed } from '../../typed/node-views.mts';
import { isPathOf, leavesWhenOutside, type Check } from './containment-tests.mts';

type Node = TSESTree.Node;
const THROWS = new Set<string>(['ThrowStatement']);

function cannotReturn(statement: TSESTree.Statement): boolean {
  if (
    statement.type === AST_NODE_TYPES.VariableDeclaration ||
    statement.type === AST_NODE_TYPES.ExpressionStatement
  ) {
    return true;
  }
  if (statement.type !== AST_NODE_TYPES.IfStatement || statement.alternate !== null) {
    return false;
  }
  const { consequent } = statement;
  const body = consequent.type === AST_NODE_TYPES.BlockStatement ? consequent.body : [consequent];
  return (
    body.at(-1)?.type === AST_NODE_TYPES.ThrowStatement &&
    body.slice(0, -1).every((inner) => cannotReturn(inner))
  );
}

function localFunction(check: Check, callee: Node): TSESTree.FunctionLike | undefined {
  if (callee.type !== AST_NODE_TYPES.Identifier) {
    return undefined;
  }
  const variable = variableNamed(check.sourceCode, callee);
  const definition = variable?.defs.length === 1 ? variable.defs[0] : undefined;
  if (definition === undefined || writesOf(variable) > Number(definition.type === 'Variable')) {
    return undefined;
  }
  if (definition.type === 'FunctionName') {
    return definition.node;
  }
  const value = definition.type === 'Variable' ? definition.node.init : null;
  return value !== null && isFunctionNode(value) ? value : undefined;
}

function writesOf(variable: TSESLint.Scope.Variable | undefined): number {
  return variable?.references.filter((reference) => reference.isWrite()).length ?? 0;
}

function throwsWhenOutside(check: Check, helper: TSESTree.FunctionLike, index: number): boolean {
  const parameter = helper.params[index];
  const { body } = helper;
  if (
    parameter?.type !== AST_NODE_TYPES.Identifier ||
    body?.type !== AST_NODE_TYPES.BlockStatement
  ) {
    return false;
  }
  const variable = variableNamed(check.sourceCode, parameter);
  if (variable === undefined || writesOf(variable) > 0) {
    return false;
  }
  const inner = { ...check, variable };
  const barrier = body.body.findIndex((statement) => !cannotReturn(statement));
  const reached = barrier === -1 ? body.body : body.body.slice(0, barrier + 1);
  return reached.some((statement) => leavesWhenOutside(inner, statement, THROWS));
}

export function callsThrowingGuard(check: Check, statement: Node): boolean {
  if (statement.type !== AST_NODE_TYPES.ExpressionStatement) {
    return false;
  }
  const { expression } = statement;
  const awaited = expression.type === AST_NODE_TYPES.AwaitExpression;
  const call =
    expression.type === AST_NODE_TYPES.AwaitExpression ? expression.argument : expression;
  if (call.type !== AST_NODE_TYPES.CallExpression || call.optional) {
    return false;
  }
  const helper = localFunction(check, call.callee);
  if (helper === undefined || helper.generator || (helper.async && !awaited)) {
    return false;
  }
  const spread = call.arguments.findIndex(({ type }) => type === AST_NODE_TYPES.SpreadElement);
  const positional = spread === -1 ? call.arguments : call.arguments.slice(0, spread);
  return positional.some(
    (argument, index) => isPathOf(check, argument) && throwsWhenOutside(check, helper, index),
  );
}
