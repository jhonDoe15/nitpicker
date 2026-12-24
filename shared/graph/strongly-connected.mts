import { byText } from '../text-order/by-text.mts';
type Edge = { readonly source: string; readonly target: string };

type Visit = { readonly node: string; readonly targets: Iterator<string> };

type Search = {
  readonly next: ReadonlyMap<string, ReadonlySet<string>>;
  readonly order: Map<string, number>;
  readonly low: Map<string, number>;
  readonly open: Set<string>;
  readonly stack: string[];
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
  search.order.set(node, search.order.size);
  search.low.set(node, search.order.size - 1);
  search.open.add(node);
  search.stack.push(node);
  return { node, targets: (search.next.get(node) ?? new Set<string>()).values() };
}

function lower(search: Search, node: string, reached: number | undefined): void {
  search.low.set(node, Math.min(search.low.get(node) ?? 0, reached ?? 0));
}

function leave(search: Search, node: string, parent: string | undefined): void {
  if (parent !== undefined) {
    lower(search, parent, search.low.get(node));
  }
  if (search.low.get(node) !== search.order.get(node)) {
    return;
  }
  const component = search.stack.splice(search.stack.lastIndexOf(node));
  for (const member of component) {
    search.open.delete(member);
  }
  if (component.length > 1) {
    search.components.push(component.sort(byText));
  }
}

function walk(search: Search, start: string): void {
  const visits = [enter(search, start)];
  for (let visit = visits.at(-1); visit !== undefined; visit = visits.at(-1)) {
    const step = visit.targets.next();
    if (step.done === true) {
      visits.pop();
      leave(search, visit.node, visits.at(-1)?.node);
    } else if (!search.order.has(step.value)) {
      visits.push(enter(search, step.value));
    } else if (search.open.has(step.value)) {
      lower(search, visit.node, search.order.get(step.value));
    }
  }
}

export function stronglyConnected(nodes: readonly string[], edges: readonly Edge[]): string[][] {
  const search: Search = {
    next: adjacency(nodes, edges),
    order: new Map(),
    low: new Map(),
    open: new Set(),
    stack: [],
    components: [],
  };
  for (const node of nodes) {
    if (!search.order.has(node)) {
      walk(search, node);
    }
  }
  return search.components.sort((left, right) => byText(left[0] ?? '', right[0] ?? ''));
}
