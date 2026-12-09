import { Parser } from 'web-tree-sitter';
function f(node) { switch (node.type) { case 'type_pattern': return 1; default: return node.childForFieldName('name'); } }