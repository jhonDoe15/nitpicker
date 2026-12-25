import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { isThenable } from '../../../promises/cannot-reject.mts';
import { nameOf, staticMethod, type SourceCode } from '../../../typed/node-views.mts';
import { ancestorsOf } from '../../../analysis/ancestry/ancestry.mts';
import { isFunctionNode, unwrapExpression, type FunctionNode } from '../../scope/close-scopes.mts';
import { attemptsOf, canStoreFailure, type FailureScope } from './failing-values.mts';
import {
  entryName,
  functionReads,
  type FunctionReads,
  type KnownReads,
} from './entries/function-reads.mts';
import { isStoredOnceAndServed } from './hits.mts';
import type { MapReader } from './kept-maps.mts';

function holdsPromise(scope: FailureScope, value: TSESTree.Node): boolean {
  const stored = unwrapExpression(value);
  const attempts = stored.type === AST_NODE_TYPES.Identifier ? attemptsOf(scope, stored) : [];
  return [value, ...attempts].some((node) => isThenable(scope.checker, scope.nodeMap.get(node)));
}

type Store = {
  readonly receiver: TSESTree.Node;
  readonly key: TSESTree.Node;
  readonly value: TSESTree.Node;
};

function storeOf(call: TSESTree.CallExpression): Store | undefined {
  const called = staticMethod(call);
  const [key, value] = call.arguments;
  return called?.name === 'set' && key !== undefined && value !== undefined
    ? { receiver: called.receiver, key, value }
    : undefined;
}

export type Known = { readonly reads: KnownReads; readonly isKeptMap: MapReader };

function readsOf(sourceCode: SourceCode, known: KnownReads, fn: FunctionNode): FunctionReads {
  const reads = known.get(fn) ?? functionReads(sourceCode, fn);
  known.set(fn, reads);
  return reads;
}

export function keptFailureOf(
  scope: Omit<FailureScope, 'map'> & { readonly known: Known },
  call: TSESTree.CallExpression,
): string | undefined {
  const { sourceCode, known } = scope;
  const store = storeOf(call);
  const fn = ancestorsOf(call).find(isFunctionNode);
  if (store === undefined || fn === undefined) {
    return undefined;
  }
  const map = sourceCode.getText(unwrapExpression(store.receiver));
  const entry = entryName(map, sourceCode.getText(unwrapExpression(store.key)));
  const reads = readsOf(sourceCode, known.reads, fn);
  return isStoredOnceAndServed({ reads, sourceCode, fn, entry }, call) &&
    known.isKeptMap(call, store.receiver) &&
    !reads.handledApart.has(String(nameOf(unwrapExpression(store.value)))) &&
    holdsPromise({ ...scope, map }, store.value) &&
    canStoreFailure({ ...scope, map }, store.value)
    ? map
    : undefined;
}
