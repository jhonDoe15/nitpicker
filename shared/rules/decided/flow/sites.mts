import { afterEffects, effectsOf, fact } from '../facts.mts';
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
  const parts = node.children.filter(({ kind }) => kind !== 'block' && kind !== 'lambda');
  return isArm(node) ? parts.slice(0, -1) : parts;
}

function afterRunning(
  nodes: readonly FlowNode[],
  facts: readonly Fact[],
  flow: Flow,
): readonly Fact[] {
  const run = nodes.filter(({ kind }) => kind !== 'lambda');
  if (facts.length === 0 || run.length === 0) {
    return facts;
  }
  const kept = afterEffects(facts, effectsOf(run, flow), flow.mutable);
  return kept.length === facts.length ? facts : kept;
}

export function factsAtEnd(node: FlowNode, facts: readonly Fact[], flow: Flow): readonly Fact[] {
  const lastParts = chainOf(node, ({ kind, children }) =>
    kind === 'lambda' ? undefined : children.at(-1),
  );
  const ran = lastParts
    .filter(({ kind }) => kind !== 'lambda')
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

export function sitesIn(root: FlowNode, flow: Flow): Site[] {
  const sites: Site[] = [];
  const pending: Pending[] = [{ node: root, within: '', extra: [] }];
  for (const site of pending) {
    const { node, within, extra } = site;
    if (node.kind === 'conditional' || (node !== root && node.kind === 'if')) {
      sites.push({ node: present(node.children[0]), extra });
    } else if (isChain(node) && within !== node.value) {
      sites.push({ node, extra });
    }
    appendAll(sites, armSites(site, flow));
    const chain = isChain(node) ? textOf(node.value) : '';
    const branches = node.kind === 'conditional' ? branchFacts(node, flow) : [];
    appendAll(
      pending,
      placesBelow(site, flow).map((place) => {
        const told = branches[node.children.indexOf(place.node) - 1] ?? [];
        const known = told.length === 0 ? place.extra : [...place.extra, ...told];
        return { node: place.node, within: chain, extra: known };
      }),
    );
  }
  return sites;
}
