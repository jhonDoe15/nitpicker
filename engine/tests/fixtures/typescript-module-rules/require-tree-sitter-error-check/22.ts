import type { Node } from 'web-tree-sitter';
export const parameters = (node: Node) => node.namedChildren[0];