export interface Item { id: string; title: string; kind: string; parentId?: string; children: Item[] }
export interface Edge { from: string; to: string }
export interface Graph { items: Item[]; edges: Edge[] }
export function below(graph: Graph, start: string): Set<string> {
  const found = new Set<string>();
  const waiting = [start];
  while (waiting.length > 0) {
    const current = waiting.pop();
    for (const edge of graph.edges) {
      if (edge.from !== current || found.has(edge.to)) continue;
      found.add(edge.to);
      waiting.push(edge.to);
    }
  }
  return found;
}
