import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { isFunctionNode } from '../../analysis/constant-resolution.mts';
import { boundVariable } from '../../async/async-contexts.mts';
import { memberName, type Context } from '../../security/security-values.mts';
import type { FunctionNode } from '../../typed/node-views.mts';
import { ancestorsOf } from '../../analysis/ancestry/ancestry.mts';
import { isShortCount, isShortList } from './short-lists.mts';

export type Repeater = { readonly scope: TSESTree.Node; readonly entry: TSESTree.Node };

const ELEMENT_METHODS = new Set<string | undefined>([
  'sort',
  'toSorted',
  'map',
  'flatMap',
  'forEach',
  'filter',
  'reduce',
  'reduceRight',
  'some',
  'every',
  'find',
  'findIndex',
  'findLast',
  'findLastIndex',
]);
const SORTS = new Set<string | undefined>(['sort', 'toSorted']);
const LOOPS = new Set<string>([
  AST_NODE_TYPES.ForStatement,
  AST_NODE_TYPES.ForOfStatement,
  AST_NODE_TYPES.ForInStatement,
  AST_NODE_TYPES.WhileStatement,
  AST_NODE_TYPES.DoWhileStatement,
]);
const LEAVES = new Set<string>([AST_NODE_TYPES.ReturnStatement, AST_NODE_TYPES.ThrowStatement]);

function isArrayFrom(member: TSESTree.MemberExpression): boolean {
  const { object } = member;
  return (
    memberName(member) === 'from' &&
    object.type === AST_NODE_TYPES.Identifier &&
    object.name === 'Array'
  );
}

function iteratedBy(context: Context, fn: FunctionNode): boolean {
  const call = fn.parent;
  if (
    call.type !== AST_NODE_TYPES.CallExpression ||
    call.callee.type !== AST_NODE_TYPES.MemberExpression
  ) {
    return false;
  }
  const [first, second] = call.arguments;
  if (isArrayFrom(call.callee)) {
    return second === fn && !isShortList(context, call);
  }
  return (
    first === fn &&
    ELEMENT_METHODS.has(memberName(call.callee)) &&
    !isShortList(context, call.callee.object)
  );
}

function isSortedWith(
  call: TSESTree.Node | undefined,
  comparator: TSESTree.Identifier | TSESTree.JSXIdentifier,
): call is TSESTree.CallExpression {
  return (
    call?.type === AST_NODE_TYPES.CallExpression &&
    call.callee.type === AST_NODE_TYPES.MemberExpression &&
    SORTS.has(memberName(call.callee)) &&
    call.arguments[0] === comparator
  );
}

function sortOf(context: Context, fn: FunctionNode): TSESTree.Node | undefined {
  for (const { identifier } of boundVariable(context, fn)?.references ?? []) {
    const call = identifier.parent;
    if (isSortedWith(call, identifier)) {
      return call;
    }
  }
  return undefined;
}

function loopsOver(context: Context, loop: TSESTree.Node, child: TSESTree.Node): boolean {
  if (loop.type === AST_NODE_TYPES.ForOfStatement) {
    return child === loop.body && !isShortList(context, loop.right);
  }
  if (loop.type === AST_NODE_TYPES.ForInStatement) {
    return child === loop.body;
  }
  if (loop.type === AST_NODE_TYPES.ForStatement) {
    return child !== loop.init && !isShortCount(context, loop);
  }
  return true;
}

function entryOf(context: Context, fn: FunctionNode): TSESTree.Node | undefined {
  return iteratedBy(context, fn) ? fn.parent : sortOf(context, fn);
}

function isRepeatingLoop(context: Context, loop: TSESTree.Node, child: TSESTree.Node): boolean {
  return LOOPS.has(loop.type) && loopsOver(context, loop, child);
}

export function repeaterOf(context: Context, node: TSESTree.Node): Repeater | undefined {
  let child = node;
  let repeater: Repeater | undefined;
  let leaves = false;
  for (const current of ancestorsOf(node)) {
    if (!leaves && isRepeatingLoop(context, current, child)) {
      repeater = { scope: current, entry: current };
    }
    leaves ||= LEAVES.has(current.type);
    const entry = isFunctionNode(current) ? entryOf(context, current) : undefined;
    if (isFunctionNode(current) && entry === undefined) {
      return repeater;
    }
    if (entry !== undefined) {
      repeater = { scope: current, entry };
      leaves = false;
    }
    child = current;
  }
  return repeater;
}
