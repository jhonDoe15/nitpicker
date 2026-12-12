import type { Node } from 'web-tree-sitter';
function parameters(node: Node) { if (node.hasError) { return []; } return node.namedChildren[0]; }