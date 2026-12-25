import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type TypeScript from 'typescript';
import { nameOf } from '../../typed/node-views.mts';
import { outermostWrapper } from '../../analysis/ancestry/ancestry.mts';
import { ts } from '../../typed/typescript-views.mts';
import { lastOf } from '../../../../../../../shared/lists/lists.mts';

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
const TERMINAL_METHODS = new Set([
  'exec',
  'then',
  'first',
  'execute',
  'executeTakeFirst',
  'executeTakeFirstOrThrow',
  'getMany',
  'getOne',
  'getOneOrFail',
  'getRawMany',
  'getRawOne',
  'getManyAndCount',
  'getCount',
  'getExists',
  'stream',
]);

export function isTerminalMethod(method: string | undefined): boolean {
  return method !== undefined && TERMINAL_METHODS.has(method);
}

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

function tsOuter(call: TypeScript.Node): TypeScript.Node {
  const chain = [call];
  for (const node of chain) {
    const { parent } = node;
    if (ts.isParenthesizedExpression(parent) || ts.isAsExpression(parent)) {
      chain.push(parent);
    }
  }
  return lastOf(chain, call);
}

function isTsCollected(node: TypeScript.Node): boolean {
  const { parent } = node;
  const host = ts.isArrayLiteralExpression(parent) ? parent.parent : parent;
  if (!(ts.isCallExpression(host) && ts.isPropertyAccessExpression(host.expression))) {
    return false;
  }
  const { name, expression } = host.expression;
  const combined =
    COMBINATORS.has(name.text) && ts.isIdentifier(expression) && expression.text === 'Promise';
  return name.text === 'push' || combined;
}

function isTsSunk(node: TypeScript.Node): boolean {
  const { parent } = node;
  return (
    ts.isAwaitExpression(parent) ||
    ts.isReturnStatement(parent) ||
    ts.isYieldExpression(parent) ||
    (ts.isArrowFunction(parent) && parent.body === node)
  );
}

function isTsStepped(node: TypeScript.Node): boolean {
  const { parent } = node;
  return (
    ts.isPropertyAccessExpression(parent) &&
    parent.expression === node &&
    PROMISE_STEPS.has(parent.name.text)
  );
}

export function isTsConsumed(call: TypeScript.Node): boolean {
  const node = tsOuter(call);
  return isTsSunk(node) || isTsStepped(node) || isTsCollected(node);
}
