import type { Node } from 'web-tree-sitter';
import type { Root } from 'mdast';
import type { Tree } from 'tree-sitter-java';
import type { Extended, Holder, Mixed, Parsed, ParserNode, Plain, Shape, View } from './shapes';
import { shapeOf } from './shapes';

type Receiver = { readonly child: Node; readonly shape: Shape };
type Own = { readonly children: readonly Own[] };

export const alias = (shape: Shape) => shape.children[0];
export const plain = (shape: Readonly<Plain> | undefined) => shape!.children[0];
export const own = (shape: Own) => shape.children[0];
export const library = (root: Root) => root.children[0];
export const member = (holder: Holder) => holder.shape.children[0];
export const element = (holder: Holder) => holder.shapes[0].children[0];
export const nested = ({ shape: { children: [first] }, shape }: Holder) => [first, shape.children[0]];
export const built = (node: Node) => shapeOf(node).children[0];
export const asserted = (value: unknown) => (value as Shape).children[0];
export const satisfied = (holder: Holder) => (holder.shape satisfies Shape).children[0];
export const chained = (holder?: Holder) => holder?.shape?.children[0];
const arrow = (node: Node): Shape => shapeOf(node);
export const returned = (node: Node) => arrow(node).children[0];
export const generics = (shapes: Array<Shape>) => shapes[0].children[0];
export function fixed(shape: Shape) {
  const pending = [shape] as const;
  for (const current of pending) {
    return current.children[0];
  }
}
export function taken(holder: Holder) {
  const [first] = holder.shapes;
  const { 'shape': quoted } = holder;
  return [first.children[0], quoted.children[0]];
}
export function constant(holder: Holder) {
  const { shape = holder.shape } = holder;
  const kept = shape;
  return kept.children[0];
}
export function pushed(receiver: Receiver) {
  const pending = [receiver];
  for (const { shape } of pending) {
    if (shape.children[0].kind === 'unary') {
      return true;
    }
  }
  return false;
}
export function listed(shapes: readonly Shape[]) {
  for (const shape of shapes) {
    return shape.children[0];
  }
}

export const node = (value: Node) => value.children[0];
export const renamed = (value: ParserNode) => value.children[0];
export const extended = (value: Extended) => value.children[0];
export const view = (value: View) => value.children[0];
export const parsed = (value: Parsed) => value.children[0];
export const mixed = (value: Mixed) => value.children[0];
export const grammar = (value: Tree) => value.children[0];
export const untyped = (value) => value.children[0];
export const either = (value: Shape | Node) => value.children[0];
export const held = (holder: Holder) => holder.node.children[0];
export const absent = (holder: Holder) => holder.other.children[0];
export const generic = <Shape>(value: Shape) => value.children[0];
export function child(receiver: Receiver) {
  const pending = [receiver];
  for (const { child: current } of pending) {
    return current.children[0];
  }
}
export function several(shape: Shape, value: Node) {
  for (const current of [shape, value]) {
    return current.children[0];
  }
}
export const structural = (value: { children: readonly Shape[]; text: string }) => value.children[0];
export const named = (holder: Holder, name: string) => holder[name].children[0];
export const spelled = (holder: Holder) => holder['shape'].children[0];
export const whole = (shapes: Shape[]) => shapes.children[0];
export const keys = (value: keyof Shape) => value.children[0];
export const qualified = (value: Parser.Shape) => value.children[0];
export const indexed = (value: { [name: string]: unknown }) => value.children[0];
const unannotated = () => load();
export const inferred = () => unannotated().children[0];
export function computed(holder: Holder, name: string) {
  const { [name]: current } = holder;
  return current.children[0];
}
export function unset() {
  let current;
  return current.children[0];
}
export async function awaited(holders: AsyncIterable<Holder>) {
  for await (const { shape } of holders) {
    return shape.children[0];
  }
}
