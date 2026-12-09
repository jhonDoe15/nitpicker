import type { Node } from 'web-tree-sitter';
class Reader { parameters(node: Node) { return node.namedChildren[0]; } run(node: Node) { if (node.isError) { return; } return this.parameters(node); } }