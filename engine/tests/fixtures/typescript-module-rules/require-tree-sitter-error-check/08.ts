import type { Node } from 'web-tree-sitter';
function first(node: Node) { return node.children[0]?.type; }