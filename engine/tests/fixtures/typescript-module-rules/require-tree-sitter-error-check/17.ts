import type { Node } from 'web-tree-sitter';
function parameters(node: Node) { return node.namedChildren[0]; }
if (root.hasError) { throw new Error(); }
const first = parameters(root);