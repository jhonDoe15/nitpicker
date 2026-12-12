import { Parser } from 'web-tree-sitter';
function f(node) { node = g(); if (node.type === 'type_pattern') { return node.childForFieldName('name'); } }