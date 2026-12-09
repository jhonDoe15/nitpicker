import type { Node } from 'web-tree-sitter';
function all(node: Node) { return node.children.filter(isNamed); }