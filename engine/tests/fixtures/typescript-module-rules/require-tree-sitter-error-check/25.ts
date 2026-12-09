import type { Node } from 'web-tree-sitter';
function parameters(node: Node) { return node.namedChildren[0]; }
const first = parameters(root);