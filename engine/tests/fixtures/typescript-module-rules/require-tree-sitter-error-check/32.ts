import type { Node } from 'web-tree-sitter';
function names(node: Node) { return node.children.flatMap((child) => child.namedChildren); }