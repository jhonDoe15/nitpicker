import { Parser } from 'web-tree-sitter';
function f(node) { if (node.type !== 'type_pattern') return null; node = node.parent; return node.childForFieldName('name'); }