import { Parser } from 'web-tree-sitter';
function f(node) { return node.type === 'unknown_type' && node.childForFieldName('name'); }