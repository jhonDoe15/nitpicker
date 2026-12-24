import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { chainOf, type SourceCode } from '../../typed/node-views.mts';
import { afterEffects, effectsOf, type FlowContext } from '../effects.mts';
import { fact, type Fact } from '../facts.mts';
import { isFunction, syntaxChildren } from '../syntax.mts';
import { appendAll } from '../../../../../../../shared/lists/lists.mts';

type SiteScan = { readonly sourceCode: SourceCode; readonly flow: FlowContext };
type Site = { readonly node: TSESTree.Node; readonly extra: readonly Fact[] };

const CHAINS = new Set(['&&', '||']);

function isChainHead(node: TSESTree.LogicalExpression): boolean {
  const { parent } = node;
  const continues =
    parent.type === AST_NODE_TYPES.LogicalExpression && parent.operator === node.operator;
  const isTernaryTest =
    parent.type === AST_NODE_TYPES.ConditionalExpression && parent.test === node;
  return CHAINS.has(node.operator) && !continues && !isTernaryTest;
}

function branchFacts(node: TSESTree.ConditionalExpression, scan: SiteScan, holds: boolean): Fact[] {
  const { sourceCode, flow } = scan;
  const line = String(node.test.loc.start.line);
  const text = sourceCode.getText(node.test);
  const reason = `it is in the ${holds ? 'true' : 'false'} branch of the conditional \`${text}\` on line ${line}`;
  const known = fact(node.test, sourceCode, { holds, reason });
  return afterEffects([known], effectsOf([node.test], flow), flow.mutable);
}

function afterRunning(
  nodes: readonly TSESTree.Node[],
  facts: readonly Fact[],
  flow: FlowContext,
): readonly Fact[] {
  const run = nodes.filter((node) => !isFunction(node));
  if (facts.length === 0 || run.length === 0) {
    return facts;
  }
  const kept = afterEffects(facts, effectsOf(run, flow), flow.mutable);
  return kept.length === facts.length ? facts : kept;
}

function childrenInOrder(node: TSESTree.Node): TSESTree.Node[] {
  return syntaxChildren(node).toSorted((left, right) => left.range[0] - right.range[0]);
}

export function factsAtEnd(
  node: TSESTree.Node,
  facts: readonly Fact[],
  flow: FlowContext,
): readonly Fact[] {
  const lastParts = chainOf(node, (each) =>
    isFunction(each) ? undefined : childrenInOrder(each).at(-1),
  );
  const ran = lastParts
    .filter((each) => !isFunction(each))
    .flatMap((each) => childrenInOrder(each).slice(0, -1));
  return afterRunning(ran, facts, flow);
}

function sitesInOrder({ node, extra }: Site, flow: FlowContext): Site[] {
  const sites: Site[] = [];
  let known = extra;
  for (const child of childrenInOrder(node)) {
    sites.push({ node: child, extra: known });
    known = afterRunning([child], known, flow);
  }
  return sites;
}

function childSites(site: Site, scan: SiteScan): Site[] {
  const { node, extra } = site;
  if (node.type !== AST_NODE_TYPES.ConditionalExpression) {
    return sitesInOrder(site, scan.flow);
  }
  const { test, consequent, alternate } = node;
  const kept = afterRunning([test], extra, scan.flow);
  return [
    { node: test, extra },
    { node: consequent, extra: [...kept, ...branchFacts(node, scan, true)] },
    { node: alternate, extra: [...kept, ...branchFacts(node, scan, false)] },
  ];
}

/**
 * The conditions of one expression that are checked on their own, outside nested functions: the
 * test of a conditional and each `&&`/`||` chain, with the facts of the conditional branch they
 * sit in that still hold where they run.
 */
export function sitesIn(expression: TSESTree.Node, scan: SiteScan): Site[] {
  const sites: Site[] = [];
  const pending: Site[] = [{ node: expression, extra: [] }];
  for (const site of pending) {
    const { node } = site;
    if (isFunction(node)) {
      continue;
    }
    if (node.type === AST_NODE_TYPES.ConditionalExpression) {
      sites.push({ node: node.test, extra: site.extra });
    } else if (node.type === AST_NODE_TYPES.LogicalExpression && isChainHead(node)) {
      sites.push(site);
    }
    appendAll(pending, childSites(site, scan));
  }
  return sites;
}
