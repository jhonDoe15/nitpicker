import { Parser } from 'web-tree-sitter';
function f(node) { switch (node.type) { case 'type_pattern': return node.childForFieldName('name'); } }