import { Parser } from 'web-tree-sitter';
function f(node) { switch (node.type) { case 'type_pattern': case 'instanceof_expression': return node.childForFieldName('name'); } }