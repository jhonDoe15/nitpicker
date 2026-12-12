import type { Node } from 'web-tree-sitter';
function type(node: Node) { if (node.isMissing) { return undefined; } return node.childForFieldName("type").text; }