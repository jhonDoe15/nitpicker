import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { nameOf } from './node-views.mts';
import { chainOf } from '../../../../../../shared/traversal.mts';

export type FunctionNode =
  TSESTree.FunctionDeclaration | TSESTree.FunctionExpression | TSESTree.ArrowFunctionExpression;
export type Callback = TSESTree.ArrowFunctionExpression | TSESTree.FunctionExpression;
type MaybeNode = TSESTree.Node | undefined;
type ExportNode = TSESTree.ExportNamedDeclaration | TSESTree.ExportDefaultDeclaration;
type Wrapper =
  | TSESTree.TSNonNullExpression
  | TSESTree.TSAsExpression
  | TSESTree.TSSatisfiesExpression
  | TSESTree.TSTypeAssertion
  | TSESTree.TSInstantiationExpression
  | TSESTree.ChainExpression
  | TSESTree.AwaitExpression;

export const TYPE_ASSERTIONS = [
  AST_NODE_TYPES.TSAsExpression,
  AST_NODE_TYPES.TSSatisfiesExpression,
  AST_NODE_TYPES.TSTypeAssertion,
];
const ASSERTION_WRAPPERS = [...TYPE_ASSERTIONS, AST_NODE_TYPES.TSNonNullExpression];
export const TYPE_WRAPPERS = [...ASSERTION_WRAPPERS, AST_NODE_TYPES.ChainExpression];

function isWrapper(node: TSESTree.Node): node is Wrapper {
  return (
    node.type === AST_NODE_TYPES.TSNonNullExpression ||
    node.type === AST_NODE_TYPES.TSAsExpression ||
    node.type === AST_NODE_TYPES.TSSatisfiesExpression ||
    node.type === AST_NODE_TYPES.TSTypeAssertion ||
    node.type === AST_NODE_TYPES.TSInstantiationExpression ||
    node.type === AST_NODE_TYPES.ChainExpression ||
    node.type === AST_NODE_TYPES.AwaitExpression
  );
}

function wrappedExpression(
  node: TSESTree.Node,
  kinds: readonly AST_NODE_TYPES[],
): TSESTree.Node | undefined {
  if (!isWrapper(node)) {
    return undefined;
  }
  if (!kinds.includes(node.type)) {
    return undefined;
  }
  return node.type === AST_NODE_TYPES.AwaitExpression ? node.argument : node.expression;
}

export function unwrapOf(node: TSESTree.Node, kinds: readonly AST_NODE_TYPES[]): TSESTree.Node;
export function unwrapOf(
  node: TSESTree.Node | undefined,
  kinds: readonly AST_NODE_TYPES[],
): TSESTree.Node | undefined;
export function unwrapOf(
  node: TSESTree.Node | undefined,
  kinds: readonly AST_NODE_TYPES[],
): TSESTree.Node | undefined {
  return chainOf(node, (link) => wrappedExpression(link, kinds)).at(-1);
}

export function isFunction(node: TSESTree.Node): node is FunctionNode {
  return (
    node.type === AST_NODE_TYPES.FunctionDeclaration ||
    node.type === AST_NODE_TYPES.FunctionExpression ||
    node.type === AST_NODE_TYPES.ArrowFunctionExpression
  );
}

export function soleReturnedValue(fn: FunctionNode): TSESTree.Expression | undefined {
  if (fn.body.type !== AST_NODE_TYPES.BlockStatement) {
    return fn.body;
  }
  const [only, ...rest] = fn.body.body;
  return rest.length === 0 && only?.type === AST_NODE_TYPES.ReturnStatement
    ? (only.argument ?? undefined)
    : undefined;
}

export function isExport(node: TSESTree.Node): node is ExportNode {
  return (
    node.type === AST_NODE_TYPES.ExportNamedDeclaration ||
    node.type === AST_NODE_TYPES.ExportDefaultDeclaration
  );
}

export function isCallback(node: MaybeNode): node is Callback {
  return (
    node?.type === AST_NODE_TYPES.ArrowFunctionExpression ||
    node?.type === AST_NODE_TYPES.FunctionExpression
  );
}

export function calleeNameOf(callee: TSESTree.Node): string | undefined {
  if (callee.type === AST_NODE_TYPES.Identifier) {
    return callee.name;
  }
  return callee.type === AST_NODE_TYPES.MemberExpression && !callee.computed
    ? nameOf(callee.property)
    : undefined;
}
