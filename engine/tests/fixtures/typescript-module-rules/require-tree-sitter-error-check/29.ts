import type { Node } from 'web-tree-sitter';
function typeOf(parameter: Node) { return parameter.childForFieldName("type").text; }