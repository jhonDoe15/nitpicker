import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { isFunctionNode } from '../../analysis/constant-resolution.mts';
import { ancestorsOf } from '../../typed/node-views.mts';

export type FunctionNode =
  TSESTree.ArrowFunctionExpression | TSESTree.FunctionExpression | TSESTree.FunctionDeclaration;

const ONCE_HOSTS = new Set(['useMemo', 'useState', 'once', 'memoize', 'lazy']);
const ONCE_PLACES = new Set<string>([
  AST_NODE_TYPES.PropertyDefinition,
  AST_NODE_TYPES.StaticBlock,
]);

export function runsOnce(fn: FunctionNode): boolean {
  const { parent } = fn;
  return (
    (parent.type === AST_NODE_TYPES.MethodDefinition && parent.kind === 'constructor') ||
    (parent.type === AST_NODE_TYPES.CallExpression &&
      parent.callee.type === AST_NODE_TYPES.Identifier &&
      ONCE_HOSTS.has(parent.callee.name) &&
      parent.arguments.some((argument) => argument === fn))
  );
}

function isIife(fn: FunctionNode): boolean {
  return fn.parent.type === AST_NODE_TYPES.CallExpression && fn.parent.callee === fn;
}

export function enclosingFunction(node: TSESTree.Node): FunctionNode | undefined {
  const place = ancestorsOf(node).find(
    (ancestor) => ONCE_PLACES.has(ancestor.type) || (isFunctionNode(ancestor) && !isIife(ancestor)),
  );
  return place !== undefined && isFunctionNode(place) ? place : undefined;
}

export function inCatch(node: TSESTree.Node, fn: FunctionNode): boolean {
  const path = ancestorsOf(node);
  return path
    .slice(0, path.indexOf(fn))
    .some((ancestor) => ancestor.type === AST_NODE_TYPES.CatchClause);
}
