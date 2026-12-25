import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { nameOf, nodeChildren, nodesWithoutNested } from '../../typed/node-views.mts';
import { chainOf, depthFirst } from '../../../../../../../shared/traversal.mts';
import { lastOf } from '../../../../../../../shared/lists/lists.mts';

const ACQUIRES = new Set<string>([
  'createQueryRunner',
  'getConnection',
  'connect',
  'acquire',
  'checkout',
  'lock',
  'getReader',
  'startSession',
  'rollup',
  'rolldown',
]);
const RELEASES = new Set<string>([
  'release',
  'releaseLock',
  'unlock',
  'close',
  'end',
  'destroy',
  'dispose',
  'endSession',
  'disconnect',
]);
const ESCAPING_METHODS = new Set<string>(['push', 'set', 'add', 'register', 'track', 'unshift']);
const NEEDS_AWAIT = new Set<string>(['connect', 'acquire', 'lock']);
const ESCAPING_PARENTS = new Set<string>([
  AST_NODE_TYPES.ReturnStatement,
  AST_NODE_TYPES.YieldExpression,
  AST_NODE_TYPES.ArrayExpression,
  AST_NODE_TYPES.VariableDeclarator,
  AST_NODE_TYPES.Property,
  AST_NODE_TYPES.ArrowFunctionExpression,
]);
const SCOPES = new Set<string>([
  AST_NODE_TYPES.FunctionDeclaration,
  AST_NODE_TYPES.FunctionExpression,
  AST_NODE_TYPES.ArrowFunctionExpression,
  AST_NODE_TYPES.ClassDeclaration,
  AST_NODE_TYPES.ClassExpression,
]);

type Unwrapped = { readonly node: TSESTree.Node; readonly awaited: boolean };

function wrappedPart(node: TSESTree.Node): TSESTree.Node | undefined {
  if (node.type === AST_NODE_TYPES.AwaitExpression) {
    return node.argument;
  }
  return node.type === AST_NODE_TYPES.TSAsExpression ||
    node.type === AST_NODE_TYPES.ChainExpression ||
    node.type === AST_NODE_TYPES.TSNonNullExpression
    ? node.expression
    : undefined;
}

function unwrapped(node: TSESTree.Node): Unwrapped {
  const chain = chainOf<TSESTree.Node>(node, wrappedPart);
  const awaited = chain.some((current) => current.type === AST_NODE_TYPES.AwaitExpression);
  return { node: lastOf(chain, node), awaited };
}

export function ownNodes(root: TSESTree.Node): TSESTree.Node[] {
  return nodesWithoutNested(root, SCOPES, nodeChildren);
}

type Binding = { readonly name: string; readonly init: TSESTree.Expression };

function soleBinding(statement: TSESTree.Node): Binding | undefined {
  if (
    statement.type !== AST_NODE_TYPES.VariableDeclaration ||
    statement.kind === 'using' ||
    statement.kind === 'await using' ||
    statement.declarations.length !== 1
  ) {
    return undefined;
  }
  const [{ id, init }] = statement.declarations;
  return id.type === AST_NODE_TYPES.Identifier && init !== null
    ? { name: id.name, init }
    : undefined;
}

function acquires(init: TSESTree.Expression): boolean {
  const { node, awaited } = unwrapped(init);
  if (node.type !== AST_NODE_TYPES.CallExpression) {
    return false;
  }
  const { callee } = node;
  const method = String(
    nameOf(callee.type === AST_NODE_TYPES.MemberExpression ? callee.property : callee),
  );
  return ACQUIRES.has(method) && (awaited || !NEEDS_AWAIT.has(method));
}

export function acquiredName(statement: TSESTree.Node): string | undefined {
  const binding = soleBinding(statement);
  return binding !== undefined && acquires(binding.init) ? binding.name : undefined;
}

export function releaseOf(
  node: TSESTree.Node,
  name: string,
): { call: TSESTree.CallExpression; method: string } | undefined {
  const call = unwrapped(node).node;
  if (
    call.type !== AST_NODE_TYPES.CallExpression ||
    call.callee.type !== AST_NODE_TYPES.MemberExpression ||
    call.callee.computed ||
    nameOf(call.callee.object) !== name
  ) {
    return undefined;
  }
  const method = nameOf(call.callee.property);
  return method !== undefined && RELEASES.has(method) ? { call, method } : undefined;
}

export function releasesInRecovery(nodes: readonly TSESTree.Node[], name: string): boolean {
  return nodes.some(
    (node) =>
      node.type === AST_NODE_TYPES.TryStatement &&
      [node.finalizer, node.handler?.body].some(
        (part) =>
          part !== null &&
          part !== undefined &&
          ownNodes(part).some((inner) => releaseOf(inner, name) !== undefined),
      ),
  );
}

function usedBy(node: TSESTree.Node, name: string): boolean {
  return (
    node.type === AST_NODE_TYPES.CallExpression &&
    node.callee.type === AST_NODE_TYPES.MemberExpression &&
    nameOf(node.callee.object) === name
  );
}

function handlesItself(node: TSESTree.TryStatement): boolean {
  return (
    node.handler !== null &&
    !ownNodes(node.handler).some(
      (inner) =>
        inner.type === AST_NODE_TYPES.ThrowStatement ||
        inner.type === AST_NODE_TYPES.ReturnStatement,
    )
  );
}

function exits(node: TSESTree.Node, name: string): boolean {
  return (
    node.type === AST_NODE_TYPES.AwaitExpression ||
    node.type === AST_NODE_TYPES.YieldExpression ||
    node.type === AST_NODE_TYPES.ReturnStatement ||
    node.type === AST_NODE_TYPES.ThrowStatement ||
    usedBy(node, name)
  );
}

function catchHandler(node: TSESTree.Node): TSESTree.Node | undefined {
  if (node.type !== AST_NODE_TYPES.AwaitExpression) {
    return undefined;
  }
  const call = node.argument;
  return call.type === AST_NODE_TYPES.CallExpression &&
    call.callee.type === AST_NODE_TYPES.MemberExpression &&
    nameOf(call.callee.property) === 'catch'
    ? call.arguments[0]
    : undefined;
}

function swallowsFailure(node: TSESTree.Node): boolean {
  const handler = catchHandler(node);
  return (
    (handler?.type === AST_NODE_TYPES.ArrowFunctionExpression ||
      handler?.type === AST_NODE_TYPES.FunctionExpression) &&
    !ownNodes(handler).some((inner) => inner.type === AST_NODE_TYPES.ThrowStatement)
  );
}

function opaque(root: TSESTree.Node, node: TSESTree.Node): boolean {
  return (
    (node !== root && SCOPES.has(node.type)) ||
    (node.type === AST_NODE_TYPES.TryStatement && handlesItself(node)) ||
    swallowsFailure(node)
  );
}

export function canFailBefore(statements: readonly TSESTree.Statement[], name: string): boolean {
  return statements.some((statement) =>
    [
      ...depthFirst<TSESTree.Node>(statement, (node) =>
        opaque(statement, node) ? [] : nodeChildren(node),
      ),
    ].some((node) => !swallowsFailure(node) && exits(node, name)),
  );
}

function isStoredBy(parent: TSESTree.Node | undefined, identifier: TSESTree.Node): boolean {
  return (
    parent?.type === AST_NODE_TYPES.CallExpression &&
    parent.callee.type === AST_NODE_TYPES.MemberExpression &&
    ESCAPING_METHODS.has(String(nameOf(parent.callee.property))) &&
    parent.arguments.some((argument) => argument === identifier)
  );
}

function escapesVia(identifier: TSESTree.Node): boolean {
  const { parent } = identifier;
  if (parent?.type === AST_NODE_TYPES.AssignmentExpression) {
    return parent.right === identifier;
  }
  return ESCAPING_PARENTS.has(String(parent?.type)) || isStoredBy(parent, identifier);
}

export function escapes(nodes: readonly TSESTree.Node[], name: string): boolean {
  return nodes.some(
    (node) => node.type === AST_NODE_TYPES.Identifier && node.name === name && escapesVia(node),
  );
}
