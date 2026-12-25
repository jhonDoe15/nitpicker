import {
  reachesLimit,
  withoutCycles,
  type HandedOn,
} from '../../../../../../../shared/lists/cycles/counted-cycles.mts';
import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { isFunctionNode, type SourceContext } from '../../analysis/constant-resolution.mts';
import { stepFrom, stopsAtLimit, type Counter } from './fixed-limit.mts';

export type Edge = {
  readonly source: TSESTree.Node;
  readonly target: TSESTree.Node;
  readonly node: TSESTree.Node;
};
type Handed = Omit<HandedOn<Counter>, 'isStopped'>;

function counterAt(context: SourceContext, fn: TSESTree.Node, index: number): Counter | undefined {
  const parameter = isFunctionNode(fn) ? fn.params[index] : undefined;
  const name = parameter?.type === AST_NODE_TYPES.AssignmentPattern ? parameter.left : parameter;
  if (name?.type !== AST_NODE_TYPES.Identifier) {
    return undefined;
  }
  const found = context.sourceCode.getDeclaredVariables(fn).find((each) => each.name === name.name);
  const isSteady = found?.references.every((each) => !each.isWrite() || each.init === true);
  return isSteady === true ? found : undefined;
}

function argumentsOf({ node }: Edge): readonly TSESTree.CallExpressionArgument[] {
  const call = node.parent;
  const isCallee = call?.type === AST_NODE_TYPES.CallExpression && call.callee === node;
  const spread = isCallee
    ? call.arguments.findIndex(({ type }) => type === AST_NODE_TYPES.SpreadElement)
    : 0;
  return isCallee ? call.arguments.slice(0, spread < 0 ? undefined : spread) : [];
}

function handedOn(context: SourceContext, edge: Edge, counter: Counter): Handed | undefined {
  const handed = argumentsOf(edge).flatMap((argument, index): Handed[] => {
    const step = stepFrom(context, argument, counter);
    const next = step === undefined ? undefined : counterAt(context, edge.target, index);
    return step === undefined || next === undefined ? [] : [{ counter: next, step }];
  });
  return handed.length === 1 ? handed[0] : undefined;
}

function isBoundedFrom(
  context: SourceContext,
  cycle: readonly Edge[],
  start: { readonly node: TSESTree.Node; readonly counter: Counter },
): boolean {
  return reachesLimit(cycle, start, (edge, counter) => {
    const handed = handedOn(context, edge, counter);
    const { node: call, source } = edge;
    return handed && { ...handed, isStopped: stopsAtLimit(context, { call, source }, counter) };
  });
}

export function withoutBounded(context: SourceContext, edges: readonly Edge[]): Edge[] {
  return withoutCycles(edges, (cycle) => {
    const node = cycle[0]?.source;
    return (
      isFunctionNode(node) &&
      node.params.some((_, index) => {
        const counter = counterAt(context, node, index);
        return counter !== undefined && isBoundedFrom(context, cycle, { node, counter });
      })
    );
  });
}
