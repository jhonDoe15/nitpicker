import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { chainOf } from '../../typed/node-views.mts';
import { afterEffects, effectsOf, type FlowContext } from '../effects.mts';
import { fact, type Fact } from '../facts.mts';
import { chainOperands, isFunction, syntaxChildren } from '../syntax.mts';
import type { CoercionSite, Guard } from './coercion-sites.mts';

function factsAfter(flow: FlowContext, tests: readonly TSESTree.Node[], holds: boolean): Fact[] {
  const { sourceCode, mutable } = flow;
  let known: Fact[] = [];
  for (const test of tests) {
    const reason = `it is only reached when \`${sourceCode.getText(test)}\` is ${String(holds)}`;
    known.push(fact(test, sourceCode, { holds, reason }));
    known = afterEffects(known, effectsOf([test], flow), mutable);
  }
  return known;
}

function factsOfTest(flow: FlowContext, { test, holds }: Guard): Fact[] {
  const whole = factsAfter(flow, [test], holds);
  const isChain =
    test.type === AST_NODE_TYPES.LogicalExpression && test.operator === (holds ? '&&' : '||');
  return whole.length === 0 && isChain ? factsAfter(flow, chainOperands(test), holds) : whole;
}

function runBefore(node: TSESTree.Node): TSESTree.Node[] {
  const { parent } = node;
  if (parent === undefined) {
    return [];
  }
  const earlier =
    parent.type === AST_NODE_TYPES.ConditionalExpression ? [parent.test] : syntaxChildren(parent);
  return earlier.filter((each) => each.range[1] <= node.range[0] && !isFunction(each));
}

function runBetween(branch: TSESTree.Node, site: TSESTree.Node): TSESTree.Node[] {
  const path = chainOf(site, (node) => (node === branch ? undefined : node.parent));
  return path.filter((node) => node !== branch).flatMap(runBefore);
}

function isWrittenIn(flow: FlowContext, branch: TSESTree.Node, known: Fact): boolean {
  const { writes, memberWrite } = effectsOf([branch], flow);
  return [...known.names].some((name) => writes.has(name)) || (memberWrite && known.readsMembers);
}

export function guardFacts(flow: FlowContext, { node, guards }: CoercionSite): Fact[] {
  return guards.flatMap((guard) => {
    const known = factsOfTest(flow, guard).filter((each) => !isWrittenIn(flow, guard.branch, each));
    return afterEffects(known, effectsOf(runBetween(guard.branch, node), flow), flow.mutable);
  });
}
