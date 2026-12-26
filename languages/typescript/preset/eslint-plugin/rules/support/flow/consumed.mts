import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { nameOf } from '../../typed/node-views.mts';
import { outermostWrapper } from '../../analysis/ancestry/ancestry.mts';

const PROMISE_STEPS = new Set(['then', 'catch', 'finally']);
const COMBINATORS = new Set<string | undefined>(['all', 'allSettled', 'any', 'race']);
const ESTREE_WRAPPERS = new Set<string>([
  AST_NODE_TYPES.ChainExpression,
  AST_NODE_TYPES.TSAsExpression,
  AST_NODE_TYPES.TSNonNullExpression,
  AST_NODE_TYPES.TSSatisfiesExpression,
]);
const ESTREE_SINKS = new Set<string | undefined>([
  AST_NODE_TYPES.AwaitExpression,
  AST_NODE_TYPES.ReturnStatement,
  AST_NODE_TYPES.YieldExpression,
]);

function estreeMemberName(node: TSESTree.Node | undefined): string | undefined {
  return node?.type === AST_NODE_TYPES.MemberExpression && !node.computed
    ? node.property.name
    : undefined;
}

function collects(callee: TSESTree.Node): boolean {
  const collector = estreeMemberName(callee);
  const combined =
    COMBINATORS.has(collector) &&
    callee.type === AST_NODE_TYPES.MemberExpression &&
    nameOf(callee.object) === 'Promise';
  return collector === 'push' || combined;
}

function isEstreeCollected(node: TSESTree.Node): boolean {
  const { parent } = node;
  const host = parent?.type === AST_NODE_TYPES.ArrayExpression ? parent.parent : parent;
  return host?.type === AST_NODE_TYPES.CallExpression && collects(host.callee);
}

function isPromiseStep(name: string | undefined): boolean {
  return name !== undefined && PROMISE_STEPS.has(name);
}

function isEstreeSunk(node: TSESTree.Node): boolean {
  const { parent } = node;
  return (
    ESTREE_SINKS.has(parent?.type) ||
    (parent?.type === AST_NODE_TYPES.ArrowFunctionExpression && parent.body === node)
  );
}

function isEstreeStepped(node: TSESTree.Node): boolean {
  const { parent } = node;
  return (
    parent?.type === AST_NODE_TYPES.MemberExpression &&
    parent.object === node &&
    isPromiseStep(estreeMemberName(parent))
  );
}

export function isEstreeConsumed(call: TSESTree.Node): boolean {
  const node = outermostWrapper(call, ESTREE_WRAPPERS);
  return isEstreeSunk(node) || isEstreeStepped(node) || isEstreeCollected(node);
}
