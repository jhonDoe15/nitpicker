import { Parser } from 'web-tree-sitter';
function f(node) { if (node.type === 'instanceof_expression' && node.namedChildren.length > 0) { return node.childForFieldName('name'); } }