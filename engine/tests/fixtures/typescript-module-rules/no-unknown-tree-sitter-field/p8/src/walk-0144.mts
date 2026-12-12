import { Parser } from 'web-tree-sitter';
function f(node) { if (node.type !== 'instanceof_expression') { return null; } return node.childForFieldName('name'); }