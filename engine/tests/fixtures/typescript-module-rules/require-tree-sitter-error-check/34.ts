import type { Node } from 'web-tree-sitter';
function parameters(node: Node) { return node.namedChildren[0]; }
function other(node: Node) { return node.hasError; }
function unit(node: Node) { return parameters(node); }