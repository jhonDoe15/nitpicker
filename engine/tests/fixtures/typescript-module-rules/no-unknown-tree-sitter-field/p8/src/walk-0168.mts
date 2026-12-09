import { Parser } from 'web-tree-sitter';
function f(node) { if (node.type === 'type_pattern') { const x = node.childForFieldName('name'); node = g(); return x; } }