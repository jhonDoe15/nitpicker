import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { isFunctionNode } from '../../../analysis/constant-resolution.mts';
import { importedCalleeName } from '../../../analysis/test-code-analysis.mts';
import type { ModuleBindings } from '../../../analysis/subprocess-calls.mts';
import { isNode, soleBodyValue } from '../../../typed/node-views.mts';
import { depthFirst, objectChildren } from '../../../../../../../../shared/traversal.mts';

const SET_TIMEOUT = 'setTimeout';

export function isTickFlush(delay: TSESTree.Node | undefined): boolean {
  return delay === undefined || (delay.type === AST_NODE_TYPES.Literal && delay.value === 0);
}

export function isSetTimeout(callee: TSESTree.Node): boolean {
  if (callee.type === AST_NODE_TYPES.Identifier) {
    return callee.name === SET_TIMEOUT;
  }
  return (
    callee.type === AST_NODE_TYPES.MemberExpression &&
    !callee.computed &&
    callee.object.type === AST_NODE_TYPES.Identifier &&
    ['globalThis', 'window', 'global'].includes(callee.object.name) &&
    callee.property.type === AST_NODE_TYPES.Identifier &&
    callee.property.name === SET_TIMEOUT
  );
}

function isSchedulerWait(callee: TSESTree.Node, timerPromises: ModuleBindings): boolean {
  return (
    callee.type === AST_NODE_TYPES.MemberExpression &&
    !callee.computed &&
    callee.property.type === AST_NODE_TYPES.Identifier &&
    callee.property.name === 'wait' &&
    importedCalleeName(callee.object, timerPromises) === 'scheduler'
  );
}

function singleExpression(callback: TSESTree.Node): TSESTree.Node | undefined {
  return isFunctionNode(callback) ? soleBodyValue(callback, 'ExpressionStatement') : undefined;
}

function onlyCalls(callback: TSESTree.Node | undefined, resolveName: string): boolean {
  const body = callback === undefined ? undefined : singleExpression(callback);
  return (
    body?.type === AST_NODE_TYPES.CallExpression &&
    body.callee.type === AST_NODE_TYPES.Identifier &&
    body.callee.name === resolveName
  );
}

function resolvesLater(argument: TSESTree.Node | undefined, resolveName: string): boolean {
  return (
    (argument?.type === AST_NODE_TYPES.Identifier && argument.name === resolveName) ||
    onlyCalls(argument, resolveName)
  );
}

function callsResolveTimeout(node: TSESTree.Node, resolveName: string): boolean {
  for (const current of depthFirst<object>(node, objectChildren)) {
    if (
      isNode(current) &&
      current.type === AST_NODE_TYPES.CallExpression &&
      isSetTimeout(current.callee) &&
      resolvesLater(current.arguments[0], resolveName) &&
      !isTickFlush(current.arguments[1])
    ) {
      return true;
    }
  }
  return false;
}

export function resolverName(timer: TSESTree.NewExpression): string | undefined {
  const executor = timer.arguments[0];
  return isFunctionNode(executor) && executor.params[0]?.type === AST_NODE_TYPES.Identifier
    ? executor.params[0].name
    : undefined;
}

function isTimeoutExecutor(argument: TSESTree.NewExpression): boolean {
  const resolve = resolverName(argument);
  const [executor] = argument.arguments;
  return (
    argument.callee.type === AST_NODE_TYPES.Identifier &&
    argument.callee.name === 'Promise' &&
    resolve !== undefined &&
    isFunctionNode(executor) &&
    callsResolveTimeout(executor.body, resolve)
  );
}

function isSleepCall(argument: TSESTree.CallExpression, timerPromises: ModuleBindings): boolean {
  const { callee } = argument;
  return (
    !isTickFlush(argument.arguments[0]) &&
    ((callee.type === AST_NODE_TYPES.Identifier &&
      ['sleep', 'delay', 'wait'].includes(callee.name)) ||
      importedCalleeName(callee, timerPromises) === SET_TIMEOUT ||
      isSchedulerWait(callee, timerPromises))
  );
}

export function isPromiseExecutorSleep(
  argument: TSESTree.Node,
  timerPromises: ModuleBindings,
): boolean {
  if (argument.type === AST_NODE_TYPES.NewExpression) {
    return isTimeoutExecutor(argument);
  }
  return argument.type === AST_NODE_TYPES.CallExpression && isSleepCall(argument, timerPromises);
}
