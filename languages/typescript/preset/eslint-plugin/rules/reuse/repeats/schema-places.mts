import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { isFunctionNode } from '../../analysis/constant-resolution.mts';
import {
  frameworkNames,
  isRequestHandler,
  routeHandlers,
  type HandlerFacts,
} from '../../async/async-contexts.mts';
import { reachedFromHandler } from '../../async/request-handlers/helper-calls.mts';
import { frameworkTypes } from '../../async/request-handlers/typed-handlers.mts';
import { FRAMEWORK_MODULES } from '../../async/sync-node-apis.mts';
import { bindingsOf } from '../../security/imported-names.mts';
import type { Context } from '../../security/security-values.mts';
import { nodeChildren, type FunctionNode } from '../../typed/node-views.mts';
import { ancestorsOf } from '../../analysis/ancestry/ancestry.mts';
import { repeaterOf } from './loops.mts';
import { chainEnd, depthFirst } from '../../../../../../../shared/traversal.mts';

const NEST_MODULES = new Set(['@nestjs/common']);
const FRAMEWORK_MODULE_NAMES = new Set(FRAMEWORK_MODULES);
const HOOK_NAME = /^use[A-Z0-9]/u;
const COMPONENT_NAME = /^[A-Z]/u;
const WRAPPERS = new Set(['memo', 'forwardRef']);

export function handlerFacts(
  context: Context,
  calls: readonly TSESTree.CallExpression[],
): HandlerFacts {
  const program = context.sourceCode.ast;
  const nestBindings = bindingsOf(program, NEST_MODULES);
  const frameworks = frameworkNames(program, bindingsOf(program, FRAMEWORK_MODULE_NAMES));
  return {
    handlers: routeHandlers(context, calls, frameworks),
    nestBindings,
    types: frameworkTypes(program),
  };
}

function isWrapper(node: TSESTree.Node): boolean {
  return (
    node.type === AST_NODE_TYPES.CallExpression &&
    node.callee.type === AST_NODE_TYPES.Identifier &&
    WRAPPERS.has(node.callee.name)
  );
}

function nameOfFunction(fn: FunctionNode): string {
  if (fn.type === AST_NODE_TYPES.FunctionDeclaration) {
    return String(fn.id?.name);
  }
  const holder = chainEnd<TSESTree.Node>(fn.parent, (link) =>
    isWrapper(link) ? link.parent : undefined,
  );
  return holder.type === AST_NODE_TYPES.VariableDeclarator &&
    holder.id.type === AST_NODE_TYPES.Identifier
    ? holder.id.name
    : '';
}

function has(node: TSESTree.Node, found: (child: TSESTree.Node) => boolean): boolean {
  for (const each of depthFirst(node, nodeChildren)) {
    if (found(each)) {
      return true;
    }
  }
  return false;
}

function isJsx(node: TSESTree.Node): boolean {
  return node.type === AST_NODE_TYPES.JSXElement || node.type === AST_NODE_TYPES.JSXFragment;
}

function callsHook(node: TSESTree.Node): boolean {
  return (
    node.type === AST_NODE_TYPES.CallExpression &&
    node.callee.type === AST_NODE_TYPES.Identifier &&
    HOOK_NAME.test(node.callee.name)
  );
}

function importsReact(program: TSESTree.Program): boolean {
  return program.body.some(
    (statement) =>
      statement.type === AST_NODE_TYPES.ImportDeclaration && statement.source.value === 'react',
  );
}

function isRendered(context: Context, fn: FunctionNode): boolean {
  const name = nameOfFunction(fn);
  if (HOOK_NAME.test(name)) {
    return importsReact(context.sourceCode.ast) || has(fn.body, callsHook);
  }
  return COMPONENT_NAME.test(name) && has(fn.body, isJsx);
}

export function builtRepeatedly(
  context: Context,
  node: TSESTree.Node,
  facts: HandlerFacts,
): boolean {
  if (repeaterOf(context, node) !== undefined) {
    return true;
  }
  const inPlace = ancestorsOf(node)
    .filter(isFunctionNode)
    .some((fn) => isRequestHandler(fn, facts) || isRendered(context, fn));
  return (
    inPlace || reachedFromHandler(context, node, { ...facts, ignored: () => false }) !== undefined
  );
}
