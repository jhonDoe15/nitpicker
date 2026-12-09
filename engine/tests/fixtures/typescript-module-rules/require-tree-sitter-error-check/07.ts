import type { Node } from 'web-tree-sitter';
function pair(node: Node) { const [left, right] = node.namedChildren; return left; }