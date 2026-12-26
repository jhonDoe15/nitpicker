import { afterEffects } from '../effect-merge.mts';
import { effectsOf, fact } from '../facts.mts';
import { isArm } from './arms/arms.mts';
import { nodeText } from './exits.mts';
import { textOf } from '../../../values/readers.mts';
import { appendAll } from '../../../lists/lists.mts';
import { isOneOf, present } from '../../../near-duplicates/tree/nodes.mts';
import { chainOf, depthFirst } from '../../../traversal.mts';
import type { Fact, Flow, FlowNode, Site } from '../typed/decided-types.mts';

type Pending = {
  readonly node: FlowNode;
  readonly within: string;
  readonly extra: readonly Fact[];
};

const CHAINS = new Set(['&&', '||']);

export function isChain(node: FlowNode): boolean {
  return node.kind === 'binary' && isOneOf(CHAINS, node.value);
}

export function chainOperands(chain: FlowNode): FlowNode[] {
  return [
    ...depthFirst(chain, (node: FlowNode) =>
      node.kind === 'binary' && node.value === chain.value ? node.children : [],
    ),
  ].filter((node) => node.kind !== 'binary' || node.value !== chain.value);
}

function whenArms(node: FlowNode): FlowNode[] {
  const [subject, ...arms] = node.children;
  return node.value === 'when' && subject?.kind === 'none'
    ? arms
        .filter((arm) => arm.value === 'case' && arm.children.length === 2)
        .map((arm) => present(arm.children[0]))
    : [];
}

function branchFacts(node: FlowNode, flow: Flow): Fact[][] {
  const test = present(node.children[0]);
  const line = String(test.start);
  return [true, false].map((holds) => {
    const reason = `it is in the ${holds ? 'true' : 'false'} branch of the conditional \`${nodeText(test)}\` on line ${line}`;
    const known = fact(test, flow.scope, { holds, reason });
    const surviving = known === undefined ? [] : [known];
    return afterEffects(surviving, effectsOf([test], flow), flow.mutable);
  });
}

function partsBelow(node: FlowNode): FlowNode[] {
  const parts = node.children.filter((child) => child.kind !== 'block' && !isLambda(child));
  return isArm(node) ? parts.slice(0, -1) : parts;
}

function isLambda({ kind }: FlowNode): boolean {
  return kind === 'lambda';
}

function afterRunning(
  nodes: readonly FlowNode[],
  facts: readonly Fact[],
  flow: Flow,
): readonly Fact[] {
  if (facts.length === 0) {
    return facts;
  }
  const ran = nodes.filter((node) => !isLambda(node));
  return afterEffects(facts, effectsOf(ran, flow), flow.mutable);
}

export function factsAtEnd(node: FlowNode, facts: readonly Fact[], flow: Flow): readonly Fact[] {
  const lastParts = chainOf(node, (each) => (isLambda(each) ? undefined : each.children.at(-1)));
  const ran = lastParts
    .filter((each) => !isLambda(each))
    .flatMap(({ children }) => children.slice(0, -1));
  return afterRunning(ran, facts, flow);
}

function placesBelow({ node, extra }: Site, flow: Flow): Site[] {
  const parts = new Set(partsBelow(node));
  const isBranching = node.kind === 'conditional' || node.kind === 'if';
  const places: Site[] = [];
  let known = extra;
  for (const [index, child] of node.children.entries()) {
    if (parts.has(child)) {
      places.push({ node: child, extra: known });
    }
    if (!isBranching || index === 0) {
      known = afterRunning(isArm(child) ? child.children.slice(0, -1) : [child], known, flow);
    }
  }
  return places;
}

function armSites({ node, extra }: Site, flow: Flow): Site[] {
  const arms = whenArms(node);
  return arms.map((arm, index) => {
    const earlier = arms.slice(0, index);
    return { node: arm, earlier, extra: afterRunning(earlier, extra, flow) };
  });
}

function leadSites({ node, within, extra }: Pending, root: FlowNode): Site[] {
  if (node.kind === 'conditional' || (node !== root && node.kind === 'if')) {
    return [{ node: present(node.children[0]), extra }];
  }
  return isChain(node) && within !== node.value ? [{ node, extra }] : [];
}

function pendingBelow(site: Pending, flow: Flow): Pending[] {
  const { node } = site;
  const within = isChain(node) ? textOf(node.value) : '';
  const branches = node.kind === 'conditional' ? branchFacts(node, flow) : [];
  return placesBelow(site, flow).map((place) => ({
    node: place.node,
    within,
    extra: [...place.extra, ...(branches[node.children.indexOf(place.node) - 1] ?? [])],
  }));
}

export function sitesIn(root: FlowNode, flow: Flow): Site[] {
  const sites: Site[] = [];
  const pending: Pending[] = [{ node: root, within: '', extra: [] }];
  for (const item of pending) {
    appendAll(sites, leadSites(item, root));
    appendAll(sites, armSites(item, flow));
    appendAll(pending, pendingBelow(item, flow));
  }
  return sites;
}
