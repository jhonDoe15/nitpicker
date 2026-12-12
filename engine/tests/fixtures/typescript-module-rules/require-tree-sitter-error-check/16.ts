import type { Node } from 'web-tree-sitter';
function parameters(node: Node) { return node.namedChildren[0]; }
export function unit(node: Node) { if (node.hasError) { return; } return parameters(node); }