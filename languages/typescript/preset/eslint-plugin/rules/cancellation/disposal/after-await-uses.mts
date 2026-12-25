import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { calleeName } from '../../analysis/node/call-text.mts';
import { syntaxChildren } from '../../decided/syntax.mts';
import { nameOf, nodesWithoutNested } from '../../typed/node-views.mts';
import { ancestorsOf, contains } from '../../analysis/ancestry/ancestry.mts';
import { chainOf } from '../../../../../../../shared/traversal.mts';
import { GUARD_NAME } from './disposal-flags.mts';

const FUNCTIONS = new Set<string>([
  AST_NODE_TYPES.FunctionDeclaration,
  AST_NODE_TYPES.FunctionExpression,
  AST_NODE_TYPES.ArrowFunctionExpression,
]);
const EVENT_METHODS = new Set<string>(['fire', 'emit']);
const RESOURCE_CALLS = new Set<string>([
  'setTimeout',
  'setInterval',
  'spawn',
  'fork',
  'createModel',
  'createTerminal',
]);

export type Use = { readonly node: TSESTree.Node; readonly kind: 'event' | 'resource' };

export function nodesOf(root: TSESTree.Node): readonly TSESTree.Node[] {
  return nodesWithoutNested(root, FUNCTIONS, syntaxChildren);
}

function rootsAtThis(node: TSESTree.Node): boolean {
  const chain = chainOf<TSESTree.Node>(node, (link) =>
    link.type === AST_NODE_TYPES.MemberExpression ? link.object : undefined,
  );
  return chain.at(-1)?.type === AST_NODE_TYPES.ThisExpression;
}

const ANY_RECEIVER = new Set<string>(['createModel', 'createTerminal']);
const PROCESS_RECEIVERS = new Set<string>(['cp', 'child_process', 'childProcess']);
const GLOBAL_RECEIVERS = new Set<string>(['window', 'globalThis', 'self', 'global']);
const TIMERS = new Set<string>(['setTimeout', 'setInterval']);

function memberResource(name: string, receiver: TSESTree.Expression): boolean {
  const owner = nameOf(receiver) ?? '';
  return (
    ANY_RECEIVER.has(name) ||
    (TIMERS.has(name) && GLOBAL_RECEIVERS.has(owner)) ||
    (PROCESS_RECEIVERS.has(owner) && RESOURCE_CALLS.has(name))
  );
}

function startsResource(
  node: TSESTree.CallExpression,
  name: string,
  member: TSESTree.MemberExpression | undefined,
): boolean {
  const started =
    member === undefined ? RESOURCE_CALLS.has(name) : memberResource(name, member.object);
  const awaited = TIMERS.has(name) && node.parent.type === AST_NODE_TYPES.AwaitExpression;
  return started && !awaited;
}

function callUse(node: TSESTree.CallExpression, name: string): Use | undefined {
  const member = node.callee.type === AST_NODE_TYPES.MemberExpression ? node.callee : undefined;
  if (member !== undefined && EVENT_METHODS.has(name) && rootsAtThis(member.object)) {
    return { node, kind: 'event' };
  }
  return startsResource(node, name, member) ? { node, kind: 'resource' } : undefined;
}

function useOf(node: TSESTree.Node): Use | undefined {
  if (node.type !== AST_NODE_TYPES.CallExpression) {
    return undefined;
  }
  const name = calleeName(node.callee);
  return name === undefined ? undefined : callUse(node, name);
}

function isGuard(node: TSESTree.Node, flags: ReadonlySet<string>): boolean {
  if (node.type === AST_NODE_TYPES.MemberExpression && !node.computed) {
    const property = node.property;
    return (
      property.type === AST_NODE_TYPES.Identifier &&
      (flags.has(property.name) || GUARD_NAME.test(property.name))
    );
  }
  return node.type === AST_NODE_TYPES.Identifier && GUARD_NAME.test(node.name);
}

function blockOf(node: TSESTree.Node): TSESTree.Node | undefined {
  const pending = [node];
  for (const current of pending) {
    const block = ancestorsOf(current).find(
      (entry) => entry.type === AST_NODE_TYPES.BlockStatement,
    );
    if (block === undefined) {
      return undefined;
    }
    const owner = block.parent;
    if (owner.type !== AST_NODE_TYPES.TryStatement && owner.type !== AST_NODE_TYPES.CatchClause) {
      return block;
    }
    pending.push(owner);
  }
  return undefined;
}

export function unguardedUses(method: TSESTree.Node, flags: ReadonlySet<string>): readonly Use[] {
  const nodes = nodesOf(method);
  const awaits = nodes.filter((node) => node.type === AST_NODE_TYPES.AwaitExpression);
  return nodes
    .map(useOf)
    .filter((use): use is Use => use !== undefined)
    .filter((use) => {
      const last = awaits
        .filter((awaited) => awaited.range[1] <= use.node.range[0])
        .filter((awaited) => {
          const block = blockOf(awaited);
          return block !== undefined && contains(block, use.node);
        })
        .at(-1);
      if (last === undefined) {
        return false;
      }
      const between = nodes.filter(
        (node) => node.range[0] >= last.range[1] && node.range[1] <= use.node.range[1],
      );
      return !between.some((node) => isGuard(node, flags));
    });
}
