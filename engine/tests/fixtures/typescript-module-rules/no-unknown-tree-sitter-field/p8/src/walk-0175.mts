import { Parser } from 'web-tree-sitter';
function f(c) { return c.nodeType === 'type_pattern' && c.currentFieldName === 'name'; }