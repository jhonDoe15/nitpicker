import type * as mdast from 'mdast';
import type { Node } from 'web-tree-sitter';
import type * as grammar from 'tree-sitter-java';
import { shapeOf, takenNode, takenShape, type Holder, type ParserNode, type Shape } from './barrel';
import shapes, * as barrel from './barrel';
import type Leaf from './default-shape';
import * as all from './shapes';
import held from './default-value';

const local = { shape: shapeOf(root()) };

export const starred = (shape: Shape) => shape.children[0];
export const holder = (value: Holder) => value.shape.children[0];
export const called = (node: Node) => shapeOf(node).children[0];
export const listed = () => shapes[0].children[0];
export const leaf = (value: Leaf) => value.children[0];
export const qualified = (value: all.Shape) => value.children[0];
export const member = (node: Node) => all.shapeOf(node).children[0];
export const through = (value: barrel.Shape) => value.children[0];
export const property = () => local.shape.children[0];
export const exported = () => held.shape.children[0];
export const library = (value: mdast.Root) => value.children[0];
export const taken = () => takenShape.children[0];

export const node = (value: ParserNode) => value.children[0];
export const nodeMember = (value: barrel.ParserNode) => value.children[0];
export const heldNode = (value: all.Holder) => value.node.children[0];
export const parsed = (value: grammar.Tree) => value.children[0];
export const absent = (value: all.Gone) => value.children[0];
export const untyped = () => held.held.children[0];
export const missing = () => held.gone.children[0];
export const takenApart = () => takenNode.children[0];
