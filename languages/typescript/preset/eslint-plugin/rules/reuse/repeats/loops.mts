import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { isFunctionNode } from '../../analysis/constant-resolution.mts';
import { boundVariable } from '../../async/async-contexts.mts';
import { memberName, type Context } from '../../security/security-values.mts';
import { ancestorsOf } from '../../typed/node-views.mts';
import type { FunctionNode } from '../kinds/per-call.mts';
import { isShortCount, isShortList } from './short-lists.mts';

export type Repeater = { readonly scope: TSESTree.Node; readonly entry: TSESTree.Node };

const ITERATIONS = new Set([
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
const SORTS = new Set(['sort', 'toSorted']);
const LOOPS = new Set<string>([
  AST_NODE_TYPES.ForStatement,
  AST_NODE_TYPES.ForOfStatement,
  AST_NODE_TYPES.ForInStatement,
  AST_NODE_TYPES.WhileStatement,
  AST_NODE_TYPES.DoWhileStatement,
]);
const LEAVES = new Set<string>([AST_NODE_TYPES.ReturnStatement, AST_NODE_TYPES.ThrowStatement]);

function iteratedBy(context: Context, fn: FunctionNode): boolean {
  const call = fn.parent;
  if (
    call.type !== AST_NODE_TYPES.CallExpression ||
    call.callee.type !== AST_NODE_TYPES.MemberExpression
  ) {
    return false;
  }
  const method = memberName(call.callee) ?? '';
  const [first, second] = call.arguments;
  const { object } = call.callee;
  if (method === 'from' && object.type === AST_NODE_TYPES.Identifier && object.name === 'Array') {
    return second === fn && !isShortList(context, call);
  }
  return (
    first === fn && (SORTS.has(method) || ITERATIONS.has(method)) && !isShortList(context, object)
  );
}

function sortOf(context: Context, fn: FunctionNode): TSESTree.Node | undefined {
  for (const { identifier } of boundVariable(context, fn)?.references ?? []) {
    const call = identifier.parent;
    if (
      call?.type === AST_NODE_TYPES.CallExpression &&
      call.callee.type === AST_NODE_TYPES.MemberExpression &&
      SORTS.has(memberName(call.callee) ?? '') &&
      call.arguments[0] === identifier
    ) {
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

export function repeaterOf(context: Context, node: TSESTree.Node): Repeater | undefined {
  let child = node;
  let repeater: Repeater | undefined;
  let leaves = false;
  for (const current of ancestorsOf(node)) {
    if (!leaves && LOOPS.has(current.type) && loopsOver(context, current, child)) {
      repeater = { scope: current, entry: current };
    }
    leaves ||= LEAVES.has(current.type);
    if (isFunctionNode(current)) {
      const entry = iteratedBy(context, current) ? current.parent : sortOf(context, current);
      if (entry === undefined) {
        return repeater;
      }
      repeater = { scope: current, entry };
      leaves = false;
    }
    child = current;
  }
  return repeater;
}
