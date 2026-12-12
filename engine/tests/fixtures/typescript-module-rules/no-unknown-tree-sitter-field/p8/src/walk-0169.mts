import { Parser } from 'web-tree-sitter';
function f(node) { switch (node.type) { case 'method_declaration': return 1; case 'type_pattern': return node.childForFieldName('name'); } }