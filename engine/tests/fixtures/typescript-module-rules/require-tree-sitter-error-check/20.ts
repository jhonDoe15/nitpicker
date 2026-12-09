import type { Node } from 'web-tree-sitter';
function a(node: Node) { return node.namedChildren[0] ?? b(node); }
function b(node: Node) { return a(node); }