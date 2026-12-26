import type { Node } from 'web-tree-sitter';

type Fields = { readonly kind: string };
export type Shape = Fields & { readonly children: readonly Shape[] };
export interface Plain {
  children: Plain[];
}
export interface Extended extends Node {
  children: Extended[];
}
export type View = { readonly type: string; readonly children: readonly View[] };
export interface Parsed {
  children: Parsed[];
  hasError(): boolean;
}
export type Mixed = Fields & Node;
export type { Node as ParserNode } from 'web-tree-sitter';
export type Holder = { readonly shape: Shape; readonly node: Node; readonly shapes: Shape[] };
export function shapeOf(node: Node): Shape {
  return { kind: node.type, children: [] };
}
const taken: Holder = read();
export const { shape: takenShape, node: takenNode } = taken;
