export const height = (node: N): number => node.left ? 1 + Math.max(height(node.left), height(node.left)) : 0;
type N = { left?: N };