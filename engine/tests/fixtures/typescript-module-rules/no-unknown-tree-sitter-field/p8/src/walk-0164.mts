import { Parser } from 'web-tree-sitter';
function f(node) { return 'type_pattern' === node.type && node.childForFieldName('name'); }