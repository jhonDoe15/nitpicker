import { Parser } from 'web-tree-sitter';
function f(node) { if (node.type === 'type_pattern') { return 1; } return node.childForFieldName('name'); }