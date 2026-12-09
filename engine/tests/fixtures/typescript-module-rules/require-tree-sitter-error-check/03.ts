import type { Node } from 'web-tree-sitter';
function all(node: Node) { for (const child of node.children) { visit(child); } }