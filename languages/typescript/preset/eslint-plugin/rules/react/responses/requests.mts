import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { memberRoot, nameOf, nodeChildren, type SourceCode } from '../../typed/node-views.mts';
import { depthFirst } from '../../../../../../../shared/traversal.mts';
import { variableNamed } from '../../analysis/ancestry/ancestry.mts';
import {
  calleeNameOf,
  descendantsOf,
  enclosingFunction,
  nodesOutsideNestedFunctions,
  type FunctionNode,
} from '../react-effects.mts';
import { covers } from './staleness.mts';
import { functionBehind, functionName } from './text-handlers.mts';
import { mentions, type Values } from './value-flow.mts';

const SEARCHES = /^(?:search|find|query|lookup|suggest|autocomplete|geocode)/iu;
const STOPS =
  /abort|signal|controller|cancel|latest|newest|stale|outdated|mutex|semaphore|acquire|queue/iu;
const STORES = /cache|storage|store|map|db|params/iu;
const UNRELATED = new Set(['current', 'files', 'checked']);
const AXIOS = 'axios';

function subtree(root: TSESTree.Node): TSESTree.Node[] {
  return [root, ...descendantsOf(root)];
}

function changedTarget(node: TSESTree.Node): TSESTree.Node | undefined {
  if (node.type === AST_NODE_TYPES.AssignmentExpression) {
    return node.left;
  }
  return node.type === AST_NODE_TYPES.UpdateExpression ? node.argument : undefined;
}

function changesOutside(sourceCode: SourceCode, fn: FunctionNode, node: TSESTree.Node): boolean {
  const target = changedTarget(node);
  const root = target === undefined ? undefined : memberRoot(target);
  if (root?.type !== AST_NODE_TYPES.Identifier) {
    return false;
  }
  const definitions = variableNamed(sourceCode, root)?.defs ?? [];
  return !definitions.some(({ name }) => covers(fn, name));
}

export function isHandledElsewhere(sourceCode: SourceCode, fn: FunctionNode): boolean {
  return subtree(fn).some(
    (node) =>
      changesOutside(sourceCode, fn, node) ||
      (node.type === AST_NODE_TYPES.Identifier &&
        (STOPS.test(node.name) || UNRELATED.has(node.name))),
  );
}

function writes(call: TSESTree.CallExpression): boolean {
  return call.arguments.flatMap(subtree).some((node) => {
    const isMethod = node.type === AST_NODE_TYPES.Property && nameOf(node.key) === 'method';
    return isMethod && !(node.value.type === AST_NODE_TYPES.Literal && node.value.value === 'GET');
  });
}

function isAddress(node: TSESTree.Node | undefined): boolean {
  return (
    node !== undefined &&
    subtree(node).some(
      (each) =>
        (each.type === AST_NODE_TYPES.Literal &&
          typeof each.value === 'string' &&
          each.value.includes('/')) ||
        (each.type === AST_NODE_TYPES.TemplateElement && each.value.raw.includes('/')),
    )
  );
}

function isUnbound(sourceCode: SourceCode, name: TSESTree.Identifier): boolean {
  return (variableNamed(sourceCode, name)?.defs ?? []).length === 0;
}

function hidesOptions(call: TSESTree.CallExpression): boolean {
  const [, options] = call.arguments;
  return (
    options !== undefined &&
    (options.type !== AST_NODE_TYPES.ObjectExpression ||
      options.properties.some((each) => each.type === AST_NODE_TYPES.SpreadElement))
  );
}

function requestsByName(sourceCode: SourceCode, callee: TSESTree.Identifier): boolean {
  return (callee.name === 'fetch' && isUnbound(sourceCode, callee)) || callee.name === AXIOS;
}

function getsFrom(client: TSESTree.Node, address: TSESTree.Node | undefined): boolean {
  const owner = nameOf(client) ?? '';
  return owner === AXIOS || (owner !== '' && !STORES.test(owner) && isAddress(address));
}

function isRequest(sourceCode: SourceCode, call: TSESTree.CallExpression): boolean {
  const { callee } = call;
  if (hidesOptions(call)) {
    return false;
  }
  if (callee.type === AST_NODE_TYPES.Identifier) {
    return requestsByName(sourceCode, callee);
  }
  return (
    callee.type === AST_NODE_TYPES.MemberExpression &&
    calleeNameOf(callee) === 'get' &&
    getsFrom(callee.object, call.arguments[0])
  );
}

function asks(sourceCode: SourceCode, fn: FunctionNode, isSearch: boolean): boolean {
  return nodesOutsideNestedFunctions(fn).some(
    (node) =>
      node.type === AST_NODE_TYPES.CallExpression &&
      isRequest(sourceCode, node) &&
      (isSearch || !writes(node)),
  );
}

function isSearchFunction(call: TSESTree.CallExpression): boolean {
  const fn = enclosingFunction(call);
  return fn !== undefined && SEARCHES.test(functionName(fn) ?? '');
}

function isRead(sourceCode: SourceCode, call: TSESTree.CallExpression, name: string): boolean {
  if (isRequest(sourceCode, call)) {
    return isSearchFunction(call) || !writes(call);
  }
  const fn = functionBehind(sourceCode, call.callee);
  return (
    fn !== undefined &&
    !isHandledElsewhere(sourceCode, fn) &&
    asks(sourceCode, fn, SEARCHES.test(name))
  );
}

function waitedParts(node: TSESTree.Node): readonly TSESTree.Node[] {
  if (
    node.type !== AST_NODE_TYPES.CallExpression ||
    node.callee.type !== AST_NODE_TYPES.MemberExpression
  ) {
    return [];
  }
  const { object } = node.callee;
  const [list] = node.arguments;
  const isAll = nameOf(object) === 'Promise' && list?.type === AST_NODE_TYPES.ArrayExpression;
  return isAll ? nodeChildren(list) : [object];
}

function awaitedCalls(node: TSESTree.Node): TSESTree.CallExpression[] {
  return [...depthFirst(node, waitedParts)].filter(
    (part) => part.type === AST_NODE_TYPES.CallExpression,
  );
}

export function readerOf(
  sourceCode: SourceCode,
  node: TSESTree.Node,
  text: Values,
): string | undefined {
  const calls = node.type === AST_NODE_TYPES.AwaitExpression ? awaitedCalls(node.argument) : [];
  return calls
    .filter((call) => call.arguments.some((argument) => mentions(sourceCode, argument, text)))
    .map((call) => ({ call, name: calleeNameOf(call.callee) }))
    .find(({ call, name }) => name !== undefined && isRead(sourceCode, call, name))?.name;
}
