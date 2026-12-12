import { Parser } from 'web-tree-sitter';
function f(node) { return node.type === 'instanceof_expression' ? node.childForFieldName('name') : null; }