import { Parser } from 'web-tree-sitter';
function f(node) { return node.type === 'type_pattern' ? node.childForFieldName('name') : null; }