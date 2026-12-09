import { Parser } from 'web-tree-sitter';
function f(node) { switch (node.nodeType) { case 'type_pattern': case 'method_declaration': return node.childForFieldName('left'); } }