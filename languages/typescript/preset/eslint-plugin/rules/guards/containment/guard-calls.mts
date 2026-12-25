import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { isFunctionNode } from '../../analysis/constant-resolution.mts';
import { variableNamed } from '../../analysis/ancestry/ancestry.mts';
import { appendAll } from '../../../../../../../shared/lists/lists.mts';
import { isPathOf, leavesWhenOutside, type Check } from './containment-tests.mts';

const { DefinitionType } = TSESLint.Scope;

type Node = TSESTree.Node;
const THROWS = new Set<string>(['ThrowStatement']);

function statementsOf(statement: TSESTree.Statement): TSESTree.Statement[] {
  return statement.type === AST_NODE_TYPES.BlockStatement ? statement.body : [statement];
}

function cannotReturn(first: TSESTree.Statement): boolean {
  const pending = [first];
  for (const statement of pending) {
    if (
      statement.type === AST_NODE_TYPES.VariableDeclaration ||
      statement.type === AST_NODE_TYPES.ExpressionStatement
    ) {
      continue;
    }
    if (statement.type !== AST_NODE_TYPES.IfStatement || statement.alternate !== null) {
      return false;
    }
    const body = statementsOf(statement.consequent);
    if (body.at(-1)?.type !== AST_NODE_TYPES.ThrowStatement) {
      return false;
    }
    appendAll(pending, body.slice(0, -1));
  }
  return true;
}

function onlyDefinition(
  check: Check,
  callee: TSESTree.Identifier,
): TSESLint.Scope.Definition | undefined {
  const variable = variableNamed(check.sourceCode, callee);
  const definition = variable?.defs.length === 1 ? variable.defs[0] : undefined;
  return variable !== undefined &&
    writesOf(variable) <= Number(definition?.type === DefinitionType.Variable)
    ? definition
    : undefined;
}

function localFunction(check: Check, callee: Node): TSESTree.FunctionLike | undefined {
  const definition =
    callee.type === AST_NODE_TYPES.Identifier ? onlyDefinition(check, callee) : undefined;
  if (definition?.type === DefinitionType.FunctionName) {
    return definition.node;
  }
  const value = definition?.type === DefinitionType.Variable ? definition.node.init : undefined;
  return value && isFunctionNode(value) ? value : undefined;
}

function writesOf(variable: TSESLint.Scope.Variable): number {
  return variable.references.filter((reference) => reference.isWrite()).length;
}

function throwsWhenOutside(check: Check, helper: TSESTree.FunctionLike, index: number): boolean {
  const parameter = helper.params.filter(
    (candidate) => !(candidate.type === AST_NODE_TYPES.Identifier && candidate.name === 'this'),
  )[index];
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
  const reached = barrier === -1 ? body.body : body.body.slice(0, barrier);
  return reached.some((statement) => leavesWhenOutside(inner, statement, THROWS));
}

type CalledStatement = { readonly call: TSESTree.CallExpression; readonly awaited: boolean };

function calledStatement(statement: Node): CalledStatement | undefined {
  if (statement.type !== AST_NODE_TYPES.ExpressionStatement) {
    return undefined;
  }
  const { expression } = statement;
  const awaited = expression.type === AST_NODE_TYPES.AwaitExpression;
  const call =
    expression.type === AST_NODE_TYPES.AwaitExpression ? expression.argument : expression;
  return call.type === AST_NODE_TYPES.CallExpression && !call.optional
    ? { call, awaited }
    : undefined;
}

export function callsThrowingGuard(check: Check, statement: Node): boolean {
  const called = calledStatement(statement);
  if (called === undefined) {
    return false;
  }
  const { call, awaited } = called;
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
