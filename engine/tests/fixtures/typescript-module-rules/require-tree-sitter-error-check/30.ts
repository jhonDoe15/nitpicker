import type { Node } from 'web-tree-sitter';
const typeOf = (parameter: Node) => parameter.childForFieldName("type")!.text;