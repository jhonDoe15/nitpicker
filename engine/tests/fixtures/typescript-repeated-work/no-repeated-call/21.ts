export function walk(node: N): number { if (node.left) { return walk(node.left); } return walk(node.left!); }
type N = { left?: N };