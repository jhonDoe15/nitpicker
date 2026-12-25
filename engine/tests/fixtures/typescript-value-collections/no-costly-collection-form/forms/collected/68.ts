export function neighbours(ids: string[], edges: Edge[], visit: Visit) {
  for (const id of ids) {
    for (const edge of edges) {
      if (edge.source !== id) continue;
      visit(edge.target);
    }
  }
}