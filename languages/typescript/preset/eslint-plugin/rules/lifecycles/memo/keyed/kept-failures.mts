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
  readonly fn: FunctionNode;
};

function storeOf(call: TSESTree.CallExpression): Store | undefined {
  const called = staticMethod(call);
  const [key, value] = call.arguments;
  const fn = ancestorsOf(call).find(isFunctionNode);
  return called?.name === 'set' && key !== undefined && value !== undefined && fn !== undefined
    ? { receiver: called.receiver, key, value, fn }
    : undefined;
}

export type Known = {
  readonly reads: KnownReads;
  readonly ownerKeeping: MapReader;
  readonly isShortLived: (owner: TSESTree.Node) => boolean;
};

function isShortLivedOwner({ isShortLived }: Known, owner: TSESTree.Node): boolean {
  return (
    owner.type !== AST_NODE_TYPES.Program &&
    isShortLived(owner.type === AST_NODE_TYPES.ClassBody ? owner.parent : owner)
  );
}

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
  if (store === undefined) {
    return undefined;
  }
  const { fn } = store;
  const map = sourceCode.getText(unwrapExpression(store.receiver));
  const entry = entryName(map, sourceCode.getText(unwrapExpression(store.key)));
  const reads = readsOf(sourceCode, known.reads, fn);
  const isServed = isStoredOnceAndServed({ reads, sourceCode, fn, entry }, call);
  const owner = isServed ? known.ownerKeeping(call, store.receiver) : undefined;
  return owner !== undefined &&
    !reads.handledApart.has(String(nameOf(unwrapExpression(store.value)))) &&
    holdsPromise({ ...scope, map }, store.value) &&
    canStoreFailure({ ...scope, map }, store.value) &&
    !isShortLivedOwner(known, owner)
    ? map
    : undefined;
}
