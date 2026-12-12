import { Parser } from 'web-tree-sitter';
function f() { return this.type === 'type_pattern' && this.childForFieldName('name'); }