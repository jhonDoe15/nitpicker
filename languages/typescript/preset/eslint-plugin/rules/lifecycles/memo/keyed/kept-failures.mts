import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { isThenable } from '../../../promises/cannot-reject.mts';
import { ancestorsOf, staticMethod } from '../../../typed/node-views.mts';
import { isFunctionNode, unwrapExpression } from '../../scope/close-scopes.mts';
import {
  attemptsOf,
  canStoreFailure,
  isFailureHandledApart,
  type FailureScope,
} from './failing-values.mts';
import { isStoredOnceAndServed, type AskedEntries } from './hits.mts';
import { isKeptMap } from './kept-maps.mts';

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

export function keptFailureOf(
  scope: Omit<FailureScope, 'map'> & { readonly asked: AskedEntries },
  call: TSESTree.CallExpression,
): string | undefined {
  const { sourceCode, asked } = scope;
  const store = storeOf(call);
  const fn = ancestorsOf(call).find(isFunctionNode);
  if (store === undefined || fn === undefined) {
    return undefined;
  }
  const map = sourceCode.getText(unwrapExpression(store.receiver));
  const lookup = {
    asked,
    sourceCode,
    fn,
    map,
    key: sourceCode.getText(unwrapExpression(store.key)),
  };
  return isStoredOnceAndServed(lookup, call) &&
    isKeptMap(sourceCode, call) &&
    !isFailureHandledApart(fn, store.value) &&
    holdsPromise({ ...scope, map }, store.value) &&
    canStoreFailure({ ...scope, map }, store.value)
    ? map
    : undefined;
}
