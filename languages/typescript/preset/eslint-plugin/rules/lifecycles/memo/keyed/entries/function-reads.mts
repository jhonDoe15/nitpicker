import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { nameOf, staticMethod, type SourceCode } from '../../../../typed/node-views.mts';
import { depthFirst } from '../../../../../../../../../shared/traversal.mts';
import { unwrapExpression, type FunctionNode } from '../../../scope/close-scopes.mts';
import { ownNodes, returnedFrom } from '../makers.mts';

export type FunctionReads = {
  readonly asked: ReadonlySet<string>;
  readonly names: ReadonlyMap<string, ReadonlySet<string>>;
  readonly servedNames: ReadonlySet<string>;
  readonly servedEntries: ReadonlySet<string>;
  readonly handledApart: ReadonlySet<string>;
  readonly clearedNames: ReadonlySet<string>;
};
export type KnownReads = WeakMap<FunctionNode, FunctionReads>;

const HANDLING = new Set(['catch', 'then']);
const DROPPING = new Set<string>([
  AST_NODE_TYPES.ExpressionStatement,
  AST_NODE_TYPES.UnaryExpression,
]);

export function valueOf(node: TSESTree.Node): TSESTree.Node {
  const inner = unwrapExpression(node);
  return inner.type === AST_NODE_TYPES.AwaitExpression ? unwrapExpression(inner.argument) : inner;
}

export function entryName(map: string, key: string): string {
  return JSON.stringify([map, key]);
}

export function entryAsked(
  sourceCode: SourceCode,
  node: TSESTree.Node,
  method: string,
): string | undefined {
  if (node.type !== AST_NODE_TYPES.CallExpression) {
    return undefined;
  }
  const called = staticMethod(node);
  const [key] = node.arguments;
  return called?.name === method && key !== undefined
    ? entryName(
        sourceCode.getText(unwrapExpression(called.receiver)),
        sourceCode.getText(unwrapExpression(key)),
      )
    : undefined;
}

type Assigned = { readonly target: TSESTree.Node; readonly value: TSESTree.Node };

function assignedIn(node: TSESTree.Node): Assigned | undefined {
  if (node.type === AST_NODE_TYPES.VariableDeclarator && node.init !== null) {
    return { target: node.id, value: node.init };
  }
  return node.type === AST_NODE_TYPES.AssignmentExpression
    ? { target: node.left, value: node.right }
    : undefined;
}

function namesByEntry(
  sourceCode: SourceCode,
  nodes: readonly TSESTree.Node[],
): Map<string, Set<string>> {
  const names = new Map<string, Set<string>>();
  for (const node of nodes) {
    const assigned = assignedIn(node);
    const name = nameOf(assigned?.target);
    const entry = assigned && entryAsked(sourceCode, valueOf(assigned.value), 'get');
    if (name !== undefined && entry !== undefined) {
      names.set(entry, (names.get(entry) ?? new Set()).add(name));
    }
  }
  return names;
}

function servedParts(written: TSESTree.Node): TSESTree.Node[] {
  const value = valueOf(written);
  if (value.type === AST_NODE_TYPES.LogicalExpression) {
    return [value.left, value.right];
  }
  if (value.type === AST_NODE_TYPES.ConditionalExpression) {
    return [value.consequent, value.alternate];
  }
  const called = value.type === AST_NODE_TYPES.CallExpression ? staticMethod(value) : undefined;
  return called?.name === 'then' ? [called.receiver] : [];
}

function handledApart(node: TSESTree.Node): string | undefined {
  const called = node.type === AST_NODE_TYPES.CallExpression ? staticMethod(node) : undefined;
  return called !== undefined &&
    HANDLING.has(called.name) &&
    DROPPING.has(String(node.parent?.type))
    ? nameOf(called.receiver)
    : undefined;
}

export function isNothing(node: TSESTree.Node): boolean {
  return (
    (node.type === AST_NODE_TYPES.Identifier && node.name === 'undefined') ||
    (node.type === AST_NODE_TYPES.Literal && node.value === null) ||
    (node.type === AST_NODE_TYPES.UnaryExpression && node.operator === 'void')
  );
}

function clearedName(node: TSESTree.Node): string | undefined {
  return node.type === AST_NODE_TYPES.AssignmentExpression && isNothing(node.right)
    ? nameOf(node.left)
    : undefined;
}

function known(values: readonly (string | undefined)[]): Set<string> {
  return new Set(values.filter((value) => value !== undefined));
}

export function functionReads(sourceCode: SourceCode, fn: FunctionNode): FunctionReads {
  const nodes = ownNodes(fn.body);
  const awaited = nodes.flatMap((node) =>
    node.type === AST_NODE_TYPES.AwaitExpression ? [node.argument] : [],
  );
  const served = [...returnedFrom(fn), ...awaited]
    .flatMap((value) => [...depthFirst(value, servedParts)])
    .map(valueOf);
  return {
    asked: known(
      nodes.flatMap((node) => [
        entryAsked(sourceCode, node, 'get'),
        entryAsked(sourceCode, node, 'has'),
      ]),
    ),
    names: namesByEntry(sourceCode, nodes),
    servedNames: known(
      served.map((value) => (value.type === AST_NODE_TYPES.Identifier ? value.name : undefined)),
    ),
    servedEntries: known(served.map((value) => entryAsked(sourceCode, value, 'get'))),
    handledApart: known(nodes.map(handledApart)),
    clearedNames: known(nodes.map(clearedName)),
  };
}
