import { Parser } from 'web-tree-sitter';
function f(node) { if (node.type !== 'type_pattern') { return null; } return node.childForFieldName('name'); }