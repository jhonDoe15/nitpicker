import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { findVariable, isFunctionNode } from '../../analysis/constant-resolution.mts';
import { ancestorsOf, nodesWithoutNested, nodeChildren } from '../../typed/node-views.mts';
import type { Context } from '../../security/security-values.mts';
import {
  boundVariable,
  isCallbackOf,
  isRequestHandler,
  type EnclosingContext,
  type HandlerFacts,
} from '../async-contexts.mts';
import { SYNCHRONOUS_CALLBACK_METHODS } from '../sync-node-apis.mts';

type FunctionNode = EnclosingContext['fn'];
type Step = { readonly handled: boolean; readonly fn: FunctionNode };
export type Reached = { readonly helper: FunctionNode };

const CALLBACK_METHOD_NAMES = new Set(SYNCHRONOUS_CALLBACK_METHODS);
const KEEPING_OPERATORS = new Set(['??=', '||=']);
const NO_NESTED = new Set<string>();

export function isKeptInPlace(node: TSESTree.Node): boolean {
  return ancestorsOf(node).some(
    (ancestor) =>
      ancestor.type === AST_NODE_TYPES.AssignmentExpression &&
      KEEPING_OPERATORS.has(ancestor.operator),
  );
}

function written(node: TSESTree.Node): TSESTree.Node | undefined {
  if (node.type === AST_NODE_TYPES.AssignmentExpression) {
    return node.left;
  }
  return node.type === AST_NODE_TYPES.CallExpression &&
    node.callee.type === AST_NODE_TYPES.MemberExpression &&
    node.callee.property.type === AST_NODE_TYPES.Identifier &&
    node.callee.property.name === 'set'
    ? node.callee.object
    : undefined;
}

function isOutside(context: Context, target: TSESTree.Node, fn: FunctionNode): boolean {
  let root = target;
  while (root.type === AST_NODE_TYPES.MemberExpression) {
    root = root.object;
  }
  if (root.type === AST_NODE_TYPES.ThisExpression) {
    return true;
  }
  if (root.type !== AST_NODE_TYPES.Identifier) {
    return false;
  }
  const declaration = findVariable(context, root, root.name)?.defs[0]?.name;
  return declaration === undefined || !ancestorsOf(declaration).includes(fn);
}

function writesState(context: Context, fn: FunctionNode): boolean {
  return nodesWithoutNested(fn, NO_NESTED, nodeChildren).some((node) => {
    const target = written(node);
    return target !== undefined && isOutside(context, target, fn);
  });
}

function calls(variable: TSESLint.Scope.Variable): TSESTree.CallExpression[] {
  return variable.references.flatMap(({ identifier }) => {
    const call = identifier.parent;
    return call.type === AST_NODE_TYPES.CallExpression && call.callee === identifier ? [call] : [];
  });
}

function ownerOf(node: TSESTree.Node, facts: HandlerFacts): Step | undefined {
  for (const fn of ancestorsOf(node).filter(isFunctionNode)) {
    if (isRequestHandler(fn, facts)) {
      return { handled: true, fn };
    }
    if (!isCallbackOf(fn, CALLBACK_METHOD_NAMES)) {
      return { handled: false, fn };
    }
  }
  return undefined;
}

type Reach = HandlerFacts & { readonly ignored: (call: TSESTree.Node) => boolean };

function callersOf(context: Context, fn: FunctionNode, facts: Reach): Step[] {
  const variable = boundVariable(context, fn);
  if (variable === undefined || writesState(context, fn)) {
    return [];
  }
  return calls(variable)
    .filter((call) => !isKeptInPlace(call) && !facts.ignored(call))
    .map((call) => ownerOf(call, facts))
    .filter((owner) => owner !== undefined);
}

export function reachedFromHandler(
  context: Context,
  node: TSESTree.Node,
  facts: Reach,
): Reached | undefined {
  const start = ownerOf(node, facts);
  if (start === undefined || start.handled || isKeptInPlace(node)) {
    return undefined;
  }
  const pending = [start.fn];
  const seen = new Set(pending);
  for (const current of pending) {
    for (const caller of callersOf(context, current, facts)) {
      if (caller.handled) {
        return { helper: start.fn };
      }
      if (!seen.has(caller.fn)) {
        seen.add(caller.fn);
        pending.push(caller.fn);
      }
    }
  }
  return undefined;
}
