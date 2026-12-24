import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { findVariable, isFunctionNode } from '../../analysis/constant-resolution.mts';
import { ancestorsOf, nodesWithoutNested, nodeChildren } from '../../typed/node-views.mts';
import type { Context } from '../../security/security-values.mts';
import { boundVariable, isCallbackOf, type EnclosingContext } from '../async-contexts.mts';
import { SYNCHRONOUS_CALLBACK_METHODS } from '../sync-node-apis.mts';

type FunctionNode = EnclosingContext['fn'];
export type Reached = { readonly kind: EnclosingContext['kind']; readonly helper: FunctionNode };

const CALLBACK_METHOD_NAMES = new Set(SYNCHRONOUS_CALLBACK_METHODS);
const KEEPING_OPERATORS = new Set(['??=', '||=']);
const NO_NESTED = new Set<string>();

function isKeptInPlace(node: TSESTree.Node): boolean {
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

export function reachedThroughCall(
  context: Context,
  node: TSESTree.Node,
  blocked: (call: TSESTree.Node) => EnclosingContext | undefined,
): Reached | undefined {
  const helper = ancestorsOf(node)
    .filter(isFunctionNode)
    .find((fn) => !isCallbackOf(fn, CALLBACK_METHOD_NAMES));
  const variable =
    helper === undefined || helper.async ? undefined : boundVariable(context, helper);
  if (helper === undefined || variable === undefined) {
    return undefined;
  }
  if (isKeptInPlace(node) || writesState(context, helper)) {
    return undefined;
  }
  const found = calls(variable)
    .filter((call) => !isKeptInPlace(call))
    .map((call) => blocked(call))
    .find((each) => each !== undefined);
  return found === undefined ? undefined : { kind: found.kind, helper };
}
