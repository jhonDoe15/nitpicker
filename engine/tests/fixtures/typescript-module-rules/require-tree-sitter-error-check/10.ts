import type { Node } from 'web-tree-sitter';
function parameters(node: Node) { return node.namedChildren.filter((child) => child.type !== "ERROR").map(read); }