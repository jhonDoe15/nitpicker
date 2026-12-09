import { Parser } from 'web-tree-sitter';
function f(c) { return c.nodeType === 'instanceof_expression' && c.currentFieldName === 'name'; }