import type { Node } from 'web-tree-sitter';
export function parameters(node: Node) { return node.namedChildren[0]; }