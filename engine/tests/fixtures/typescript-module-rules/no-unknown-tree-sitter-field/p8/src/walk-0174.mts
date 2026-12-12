import { Parser } from 'web-tree-sitter';
function f(node) { if (node.type !== 'type_pattern') throw new Error('x'); return node.childForFieldName('name'); }