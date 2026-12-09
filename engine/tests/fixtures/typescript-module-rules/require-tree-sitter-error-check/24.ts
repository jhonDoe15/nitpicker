import type { Node } from 'web-tree-sitter';
function parameters(node: Node) { return node.namedChildren[0]; }
function unit(node: Node) { return parameters(node); }
export { unit };