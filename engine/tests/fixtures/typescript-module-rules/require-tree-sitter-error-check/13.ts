import type { Node } from 'web-tree-sitter';
const parameters = (node: Node) => node.namedChildren[0];
const middle = (node: Node) => parameters(node);
function unit(node: Node) { if (node.hasError) { return; } return middle(node); }