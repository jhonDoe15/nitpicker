import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { importedCalleeName, type ModuleBindings } from '../../analysis/subprocess-calls.mts';
import { isFunctionNode } from '../../lifecycles/scope/close-scopes.mts';
import { nameOf, nodeChildren, type SourceCode } from '../../typed/node-views.mts';
import { ancestorsOf, variableNamed } from '../../analysis/ancestry/ancestry.mts';
import { depthFirst } from '../../../../../../../shared/traversal.mts';
import { unwrapped } from '../../streams/stream-sources.mts';

const CHILD_CALLS = new Set<string>(['spawn', 'fork', 'exec', 'execFile']);
const LISTENERS = new Set<string>(['on', 'once', 'addListener', 'prependListener']);
const OUTPUT_STREAMS = new Set<string>(['stdout', 'stderr']);

export type ChildListener = {
  readonly event: string;
  readonly handler: TSESTree.Node | undefined;
  readonly receiver: TSESTree.Node;
};

export function listener(call: TSESTree.CallExpression): ChildListener | undefined {
  const { callee } = call;
  const [event, handler] = call.arguments;
  if (
    callee.type !== AST_NODE_TYPES.MemberExpression ||
    callee.computed ||
    !LISTENERS.has(String(nameOf(callee.property))) ||
    event?.type !== AST_NODE_TYPES.Literal ||
    typeof event.value !== 'string'
  ) {
    return undefined;
  }
  return { event: event.value, handler, receiver: callee.object };
}

type Child = {
  readonly node: TSESTree.Node;
  readonly text: string | undefined;
  readonly call: TSESTree.CallExpression;
};

function childCall(
  node: TSESTree.Node | undefined,
  bindings: ModuleBindings,
): TSESTree.CallExpression | undefined {
  const call = node === undefined ? undefined : unwrapped(node);
  return call?.type === AST_NODE_TYPES.CallExpression &&
    CHILD_CALLS.has(String(importedCalleeName(call.callee, bindings)))
    ? call
    : undefined;
}

function declaredChild(
  sourceCode: SourceCode,
  node: TSESTree.Identifier,
  bindings: ModuleBindings,
): Child | undefined {
  const declarator = variableNamed(sourceCode, node)?.defs[0]?.node;
  if (declarator?.type !== AST_NODE_TYPES.VariableDeclarator) {
    return undefined;
  }
  const call = childCall(declarator.init ?? undefined, bindings);
  return call === undefined ? undefined : { node: declarator, text: node.name, call };
}

export function childOf(
  sourceCode: SourceCode,
  receiver: TSESTree.Node,
  bindings: ModuleBindings,
): Child | undefined {
  const node = unwrapped(receiver);
  const call = childCall(node, bindings);
  if (call !== undefined) {
    return { node, text: undefined, call };
  }
  return node.type === AST_NODE_TYPES.Identifier
    ? declaredChild(sourceCode, node, bindings)
    : undefined;
}

export function enclosingFunction(node: TSESTree.Node): TSESTree.Node | undefined {
  return ancestorsOf(node).find(isFunctionNode);
}

const COLLECTORS = new Set(['push', 'concat', 'add']);

function assignedName(node: TSESTree.Node): string | undefined {
  if (node.type === AST_NODE_TYPES.AssignmentExpression) {
    return nameOf(node.left);
  }
  const callee = node.type === AST_NODE_TYPES.CallExpression ? node.callee : undefined;
  return callee?.type === AST_NODE_TYPES.MemberExpression &&
    COLLECTORS.has(String(nameOf(callee.property)))
    ? nameOf(callee.object)
    : undefined;
}

function assignedNames(scope: TSESTree.Node): string[] {
  return [...depthFirst(scope, nodeChildren)]
    .map(assignedName)
    .filter((name) => name !== undefined);
}

function isOutputStream(sourceCode: SourceCode, node: TSESTree.Node, child: string): boolean {
  return OUTPUT_STREAMS.has(sourceCode.getText(node).replace(`${child}.`, ''));
}

function outputListenerNames(
  sourceCode: SourceCode,
  call: TSESTree.CallExpression,
  child: string,
): string[] {
  const heard = listener(call);
  return heard?.event === 'data' &&
    isOutputStream(sourceCode, heard.receiver, child) &&
    sourceCode.getText(heard.receiver).startsWith(`${child}.`) &&
    heard.handler !== undefined
    ? assignedNames(heard.handler)
    : [];
}

function outputAssignments(sourceCode: SourceCode, node: TSESTree.Node, child: string): string[] {
  if (node.type === AST_NODE_TYPES.CallExpression) {
    return outputListenerNames(sourceCode, node, child);
  }
  return node.type === AST_NODE_TYPES.ForOfStatement &&
    isOutputStream(sourceCode, node.right, child)
    ? assignedNames(node.body)
    : [];
}

export function collectedOutput(
  sourceCode: SourceCode,
  scope: TSESTree.Node,
  child: string,
): Set<string> {
  const names = [...depthFirst(scope, nodeChildren)].flatMap((node) =>
    outputAssignments(sourceCode, node, child),
  );
  return new Set(names);
}

export function usesAny(handler: TSESTree.Node | undefined, names: ReadonlySet<string>): boolean {
  return (
    handler !== undefined &&
    names.size > 0 &&
    [...depthFirst(handler, nodeChildren)].some(
      (node) => node.type === AST_NODE_TYPES.Identifier && names.has(node.name),
    )
  );
}

export function awaitsInside(handler: TSESTree.Node | undefined): boolean {
  return (
    handler !== undefined &&
    isFunctionNode(handler) &&
    [...depthFirst<TSESTree.Node>(handler.body, nodeChildren)].some(
      (node) => node.type === AST_NODE_TYPES.AwaitExpression,
    )
  );
}

export function listensFor(
  scope: { readonly node: TSESTree.Node; readonly source: SourceCode },
  query: { readonly child: string; readonly event: string },
): boolean {
  return [...depthFirst(scope.node, nodeChildren)].some((node) => {
    const heard = node.type === AST_NODE_TYPES.CallExpression ? listener(node) : undefined;
    return heard?.event === query.event && scope.source.getText(heard.receiver) === query.child;
  });
}

const QUIET_STDIO = new Set<unknown>(['inherit', 'ignore']);

function isQuiet(value: TSESTree.Node): boolean {
  const parts = value.type === AST_NODE_TYPES.ArrayExpression ? value.elements : [value];
  return parts.every(
    (part) => part?.type === AST_NODE_TYPES.Literal && QUIET_STDIO.has(part.value),
  );
}

export function discardsOutput({ call }: { readonly call: TSESTree.CallExpression }): boolean {
  const options = call.arguments.at(-1);
  return (
    options?.type === AST_NODE_TYPES.ObjectExpression &&
    options.properties.some(
      (property) =>
        property.type === AST_NODE_TYPES.Property &&
        nameOf(property.key) === 'stdio' &&
        isQuiet(property.value),
    )
  );
}

export function testsSignal(handler: TSESTree.Node | undefined): boolean {
  if (handler === undefined || !isFunctionNode(handler)) {
    return false;
  }
  const signal = nameOf(handler.params[1]);
  return (
    signal !== undefined &&
    [...depthFirst<TSESTree.Node>(handler.body, nodeChildren)].some(
      (node) => node.type === AST_NODE_TYPES.Identifier && node.name === signal,
    )
  );
}

export function defaultsExitCode(handler: TSESTree.Node | undefined): boolean {
  if (handler === undefined || !isFunctionNode(handler)) {
    return false;
  }
  const [code] = handler.params;
  if (code?.type !== AST_NODE_TYPES.Identifier) {
    return false;
  }
  return [...depthFirst<TSESTree.Node>(handler.body, nodeChildren)].some(
    (node) =>
      node.type === AST_NODE_TYPES.LogicalExpression &&
      (node.operator === '??' || node.operator === '||') &&
      node.left.type === AST_NODE_TYPES.Identifier &&
      node.left.name === code.name &&
      node.right.type === AST_NODE_TYPES.Literal &&
      node.right.value === 0,
  );
}
