export function size(node: N): number { return node.kids.reduce((sum, kid) => sum + size(kid), 1); }
type N = { kids: N[] };