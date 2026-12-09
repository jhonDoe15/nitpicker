import type { Node } from 'web-tree-sitter';
export function parameters(node: Node) { if (node.hasError) { return []; } return node.namedChildren[0]; }