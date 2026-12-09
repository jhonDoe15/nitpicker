import type { Node } from 'web-tree-sitter';
const first = (node: Node) => node.namedChildren.length;