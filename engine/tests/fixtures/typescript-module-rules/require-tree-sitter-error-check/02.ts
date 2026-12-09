import type { Node } from 'web-tree-sitter';
function name(node: Node) { return node.childForFieldName("name") ?? undefined; }