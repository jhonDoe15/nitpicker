import type { Node } from 'web-tree-sitter';
function parameters(node: Node) { return node.namedChildren[0]; }
function unit(node: Node) { if (node.hasError) { return undefined; } return parameters(node); }