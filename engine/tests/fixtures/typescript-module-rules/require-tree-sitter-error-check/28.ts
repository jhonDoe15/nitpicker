import type { Node } from 'web-tree-sitter';
function parameters(method: Node) { return method.childForFieldName("parameters").namedChildren.map((parameter) => parameter.text); }