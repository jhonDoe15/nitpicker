import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type { Context } from '../../security/security-values.mts';
import { callEffects, methodsReached, referenceEffects } from '../../support/io-effects.mts';
import { isNode } from '../../typed/node-views.mts';
import { ACQUIRING_METHODS } from '../bounds.mts';
import { skipped, type ClientSpec } from '../io-origin.mts';
import type { Invocation } from '../origins/origin-types.mts';

type Reached = { readonly kind: ClientSpec['kind']; readonly via: string };
export type ProjectCalls = (
  context: Context,
  call: Invocation,
  depth: number,
) => Reached | undefined;

const KINDS = ['remote', 'message'] as const;
const MAX_CALLS = 4;

function calledNode(call: Invocation): TSESTree.Node {
  return isNode(call) ? call : skipped(call.callee);
}

export function projectCall(
  context: Context,
  call: Invocation,
  depth: number,
): Reached | undefined {
  const node = calledNode(call);
  const effects =
    node.type === AST_NODE_TYPES.CallExpression
      ? callEffects(node, context)
      : referenceEffects(node, context);
  const kind = KINDS.find((each) => effects.has(each));
  const [, ...path] = (kind && effects.get(kind)) ?? [];
  const via = path.at(-1);
  if (kind === undefined || via === undefined || depth + path.length >= MAX_CALLS) {
    return undefined;
  }
  const methods = methodsReached(node, context);
  return [...ACQUIRING_METHODS].some((method) => methods.has(method)) ? undefined : { kind, via };
}
