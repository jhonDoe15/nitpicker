import type { Node } from 'web-tree-sitter';
function texts(node: Node) { return node.namedChildren.map(({ text }) => text); }