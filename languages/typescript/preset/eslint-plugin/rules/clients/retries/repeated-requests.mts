import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { memberName, unwrapped, type Context } from '../../security/security-values.mts';
import { contains } from '../../analysis/ancestry/ancestry.mts';
import { calledName } from './built-clients.mts';
import type { OuterRetry } from './outer-retries.mts';
import { everyNode } from './failures/read-names.mts';

const TAKES_CODE = new Set(['filter', 'find', 'flatMap', 'map', 'sort']);
const LOG_CALLS = new Set(['log', 'info', 'warn', 'error', 'debug', 'trace']);
const PLAIN_CALLS = new Set([
  'at',
  'filter',
  'find',
  'flatMap',
  'includes',
  'join',
  'map',
  'now',
  'push',
  'replace',
  'slice',
  'sort',
  'split',
  'startsWith',
  'toISOString',
  'toString',
  'trim',
]);
const CONVERSIONS = new Set(['Boolean', 'Number', 'String']);

function isVisible(argument: TSESTree.Node): boolean {
  const isName =
    argument.type === AST_NODE_TYPES.Identifier ||
    argument.type === AST_NODE_TYPES.MemberExpression;
  const { parent } = argument;
  const takesCode =
    parent?.type === AST_NODE_TYPES.CallExpression && TAKES_CODE.has(calledName(parent));
  return (
    !(isName && takesCode) ||
    (argument.type === AST_NODE_TYPES.Identifier && CONVERSIONS.has(argument.name))
  );
}

function isPlainBuild(node: TSESTree.NewExpression): boolean {
  const name = node.callee.type === AST_NODE_TYPES.Identifier ? node.callee.name : undefined;
  return name === 'Map' || name === 'Set' || (name === 'Date' && node.arguments.length === 0);
}

function isPlainCall(node: TSESTree.CallExpression): boolean {
  const callee = unwrapped(node.callee);
  if (callee.type !== AST_NODE_TYPES.MemberExpression) {
    return false;
  }
  const name = String(memberName(callee));
  return LOG_CALLS.has(name) || (PLAIN_CALLS.has(name) && node.arguments.every(isVisible));
}

function isOwnWork(node: TSESTree.Node): boolean {
  if (node.type === AST_NODE_TYPES.CallExpression) {
    return !isPlainCall(node);
  }
  if (node.type === AST_NODE_TYPES.NewExpression) {
    return !isPlainBuild(node);
  }
  return (
    node.type === AST_NODE_TYPES.ThrowStatement ||
    node.type === AST_NODE_TYPES.ForOfStatement ||
    node.type === AST_NODE_TYPES.ContinueStatement ||
    node.type === AST_NODE_TYPES.ImportExpression ||
    node.type === AST_NODE_TYPES.TaggedTemplateExpression
  );
}

function waitsForMore(request: TSESTree.CallExpression, node: TSESTree.Node): boolean {
  if (node.type === AST_NODE_TYPES.AwaitExpression) {
    return !contains(node.argument, request);
  }
  const isDeadline = node.type === AST_NODE_TYPES.CallExpression && calledName(node) === 'timeout';
  return isDeadline && contains(request, node);
}

function isCommandOf(request: TSESTree.CallExpression, node: TSESTree.Node): boolean {
  return (
    node.type === AST_NODE_TYPES.NewExpression &&
    node.callee.type === AST_NODE_TYPES.Identifier &&
    request.arguments[0]?.type === AST_NODE_TYPES.Identifier &&
    node.parent.type === AST_NODE_TYPES.VariableDeclarator &&
    node.parent.id.type === AST_NODE_TYPES.Identifier &&
    node.parent.id.name === request.arguments[0].name
  );
}

function leavesOnSuccess(attempt: TSESTree.Node): boolean {
  if (
    attempt.type !== AST_NODE_TYPES.BlockStatement ||
    attempt.parent.type !== AST_NODE_TYPES.TryStatement
  ) {
    return true;
  }
  const last = attempt.body.at(-1)?.type;
  return last === AST_NODE_TYPES.ReturnStatement || last === AST_NODE_TYPES.BreakStatement;
}

export function doesOnlyRequest(
  context: Context,
  request: TSESTree.CallExpression,
  { attempt, whole }: OuterRetry,
): boolean {
  const handlers = everyNode(context, whole).filter(
    (node) => node.type === AST_NODE_TYPES.CatchClause,
  );
  return (
    leavesOnSuccess(attempt) &&
    !everyNode(context, attempt).some(
      (node) =>
        (waitsForMore(request, node) || (isOwnWork(node) && !contains(request, node))) &&
        !isCommandOf(request, node) &&
        !handlers.some((handler) => contains(handler, node)),
    )
  );
}
