import type { Node } from 'web-tree-sitter';
const first = root.namedChildren[0];
if (root.hasError) { throw new Error(); }