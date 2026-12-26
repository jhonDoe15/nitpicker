import type { Node } from 'web-tree-sitter';
import { withSnippet } from '../unit-parts.mts';
import type { Converted, PlacedNode, ShapeFields, ShapeNode } from './shape-types.mts';

export const NONE: ShapeNode = Object.freeze({ kind: 'none', children: Object.freeze([]) });

export function present<Value>(value: Value): NonNullable<Value> {
  if (value === null || value === undefined) {
    throw new TypeError('A syntax node the grammar guarantees is missing');
  }
  return value;
}

function isNode(value: unknown): value is Node {
  return typeof value === 'object' && value !== null;
}

export function required(node: Node, name: string): Node {
  return present(node.childForFieldName(name));
}

export function field(node: Node, name: string): Node | undefined {
  return node.childForFieldName(name) ?? undefined;
}

export function fields(node: Node, name: string): Node[] {
  return node.childrenForFieldName(name).filter(isNode);
}

export function operatorOf(source: Node): string | undefined {
  return field(source, 'operator')?.type;
}

export function at(
  shape: string | ShapeFields,
  source: Node,
  children: readonly ShapeNode[] = [],
): PlacedNode {
  const fields = typeof shape === 'string' ? { kind: shape } : shape;
  return {
    ...fields,
    children,
    start: source.startPosition.row + 1,
    end: source.endPosition.row + 1,
  };
}

export function opaque(kind: string, source: Node): PlacedNode {
  const node = at(
    { kind, value: `${source.type}:${source.text.replaceAll(/\s+/gu, ' ')}` },
    source,
  );
  return withSnippet(node, source.text);
}

export function literal(
  kind: string,
  value: (source: Node) => string = (source) => source.text,
): (source: Node) => PlacedNode {
  return (source) => at({ kind: 'literal', literal: kind, value: value(source) }, source);
}

export function numberText(source: Node): string {
  return source.text.replaceAll('_', '').toLowerCase();
}

export function grouped(
  value: string,
  source: Node,
  children: readonly ShapeNode[] = [],
): PlacedNode {
  return at({ kind: 'statement', value }, source, children);
}

export function labelledAt(kind: string, source: Node, label: Node | undefined): PlacedNode {
  return at({ kind, ...(label === undefined ? {} : { value: label.text }) }, source);
}

export function isList(value: Converted): value is readonly ShapeNode[] {
  return Array.isArray(value);
}
