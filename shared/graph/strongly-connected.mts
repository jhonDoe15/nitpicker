import { byText } from '../text-order/by-text.mts';
type Edge = { readonly source: string; readonly target: string };

type Visit = {
  readonly node: string;
  readonly order: number;
  readonly targets: Iterator<string>;
  low: number;
  open: boolean;
};

type Search = {
  readonly next: ReadonlyMap<string, ReadonlySet<string>>;
  readonly seen: Map<string, Visit>;
  readonly stack: Visit[];
  readonly components: string[][];
};

function adjacency(nodes: readonly string[], edges: readonly Edge[]): Map<string, Set<string>> {
  const next = new Map(nodes.map((node): [string, Set<string>] => [node, new Set()]));
  for (const { source, target } of edges.filter((edge) => next.has(edge.target))) {
    next.get(source)?.add(target);
  }
  return next;
}

function enter(search: Search, node: string): Visit {
  const order = search.seen.size;
  const targets = new Set(search.next.get(node)).values();
  const visit = { node, order, targets, low: order, open: true };
  search.seen.set(node, visit);
  search.stack.push(visit);
  return visit;
}

function leave(search: Search, visit: Visit, parents: readonly Visit[]): void {
  for (const parent of parents) {
    parent.low = Math.min(parent.low, visit.low);
  }
  if (visit.low !== visit.order) {
    return;
  }
  const members = search.stack.splice(search.stack.lastIndexOf(visit));
  for (const member of members) {
    member.open = false;
  }
  if (members.length > 1) {
    search.components.push(members.map(({ node }) => node).sort(byText));
  }
}

function step(search: Search, trail: Visit[], visit: Visit): void {
  const next = visit.targets.next();
  if (next.done === true) {
    trail.pop();
    leave(search, visit, trail.slice(-1));
    return;
  }
  const known = search.seen.get(next.value);
  if (known === undefined) {
    trail.push(enter(search, next.value));
  } else if (known.open) {
    visit.low = Math.min(visit.low, known.order);
  }
}

function walk(search: Search, start: string): void {
  const trail = [enter(search, start)];
  const agenda = [...trail];
  for (const visit of agenda) {
    step(search, trail, visit);
    const top = trail.at(-1);
    if (top !== undefined) {
      agenda.push(top);
    }
  }
}

export function stronglyConnected(nodes: readonly string[], edges: readonly Edge[]): string[][] {
  const search: Search = {
    next: adjacency(nodes, edges),
    seen: new Map(),
    stack: [],
    components: [],
  };
  for (const node of nodes) {
    if (!search.seen.has(node)) {
      walk(search, node);
    }
  }
  return search.components.sort((left, right) => byText(String(left[0]), String(right[0])));
}
