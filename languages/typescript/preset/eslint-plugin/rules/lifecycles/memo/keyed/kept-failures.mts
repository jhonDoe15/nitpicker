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
import { isStoredOnceAndServed } from './hits.mts';
import { isKeptMap } from './kept-maps.mts';

function holdsPromise(scope: FailureScope, value: TSESTree.Node): boolean {
  const stored = unwrapExpression(value);
  const attempts = stored.type === AST_NODE_TYPES.Identifier ? attemptsOf(scope, stored) : [];
  return [value, ...attempts].some((node) => isThenable(scope.checker, scope.nodeMap.get(node)));
}

export function keptFailureOf(
  scope: Omit<FailureScope, 'map'>,
  call: TSESTree.CallExpression,
): string | undefined {
  const { sourceCode } = scope;
  const called = staticMethod(call);
  const [key, value] = call.arguments;
  const fn = ancestorsOf(call).find(isFunctionNode);
  if (called?.name !== 'set' || value === undefined || key === undefined || fn === undefined) {
    return undefined;
  }
  const map = sourceCode.getText(unwrapExpression(called.receiver));
  const lookup = { sourceCode, fn, map, key: sourceCode.getText(unwrapExpression(key)) };
  return isStoredOnceAndServed(lookup, call) &&
    isKeptMap(sourceCode, call) &&
    !isFailureHandledApart(fn, value) &&
    holdsPromise({ ...scope, map }, value) &&
    canStoreFailure({ ...scope, map }, value)
    ? map
    : undefined;
}
