import type { Node } from 'web-tree-sitter';

export type TreeSpan = { readonly name: string; readonly start: number; readonly end: number };

export function spanOf(node: Node, name: string): TreeSpan {
  return { name, start: node.startPosition.row + 1, end: node.endPosition.row + 1 };
}

export function childOfType(node: Node, type: string): Node | undefined {
  return node.namedChildren.find((child) => child.type === type);
}

export function fieldText(node: Node, field: string): string {
  return textOf(node.childrenForFieldName(field));
}

export function textOf(nodes: readonly Node[]): string {
  return nodes.map(({ text }) => text).join('');
}
