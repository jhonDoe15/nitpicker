import type { Node } from 'web-tree-sitter';
export default function (node: Node) { return node.namedChildren[0]; }