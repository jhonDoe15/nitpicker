import type { Node } from 'web-tree-sitter';
import type { PlacedNode, ShapeNode } from '../jvm-types.mts';
import { at, codeChildren, field, present, required } from '../tree/nodes.mts';
import { placedWithSnippet } from '../jvm-views.mts';

const PREFIX_OPERATORS = new Set(['!', '-', '+']);
const POSTFIX_CHAINS = new Set(['navigation_expression', 'call_expression', 'index_expression']);

export function operatorText(source: Node): string {
  return present(field(source, 'operator')).type;
}

export function isPrefix(node: Node): boolean {
  return node.type === 'unary_expression' && PREFIX_OPERATORS.has(operatorText(node));
}

function prefixOf(node: Node): Node | undefined {
  if (isPrefix(node)) {
    return node;
  }
  const chained =
    POSTFIX_CHAINS.has(node.type) ||
    (node.type === 'unary_expression' && operatorText(node) === '!!');
  const [first] = chained ? codeChildren(node) : [];
  return first === undefined ? undefined : prefixOf(first);
}

export function liftingPrefix(
  source: Node,
  { child, shape }: { child: Node; shape: ShapeNode },
  build: (receiver: ShapeNode) => PlacedNode,
): PlacedNode {
  const prefix = shape.kind === 'unary' ? prefixOf(child) : undefined;
  if (prefix === undefined) {
    return build(shape);
  }
  const operand = required(prefix, 'argument');
  const lifted = liftingPrefix(
    source,
    { child: operand, shape: present(shape.children[0]) },
    build,
  );
  const text = source.text.slice(operand.startIndex - source.startIndex);
  return at({ kind: 'unary', value: shape.value }, source, [
    isPrefix(operand) ? lifted : placedWithSnippet(lifted, text),
  ]);
}
