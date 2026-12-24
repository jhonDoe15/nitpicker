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

function isChain(node: Node): boolean {
  return (
    POSTFIX_CHAINS.has(node.type) ||
    (node.type === 'unary_expression' && operatorText(node) === '!!')
  );
}

function prefixOperand(node: Node): Node | undefined {
  const pending = [node];
  for (const current of pending) {
    if (current.hasError) {
      return undefined;
    }
    if (isPrefix(current)) {
      return required(current, 'argument');
    }
    const [receiver] = isChain(current) ? codeChildren(current) : [];
    if (receiver !== undefined) {
      pending.push(receiver);
    }
  }
  return undefined;
}

type Receiver = { readonly child: Node; readonly shape: ShapeNode };
type Layer = { readonly value: string | undefined; readonly operand: Node };

export function liftingPrefix(
  source: Node,
  receiver: Receiver,
  build: (receiver: ShapeNode) => PlacedNode,
): PlacedNode {
  const layers: Layer[] = [];
  const pending = [receiver];
  for (const { child, shape } of pending) {
    const operand = shape.kind === 'unary' ? prefixOperand(child) : undefined;
    if (operand !== undefined) {
      layers.push({ value: shape.value, operand });
      const [inner] = shape.children;
      pending.push({ child: operand, shape: present(inner) });
    }
  }
  const built = build(present(pending.at(-1)).shape);
  const innermost = layers.at(-1);
  if (innermost === undefined) {
    return built;
  }
  const text = source.text.slice(innermost.operand.startIndex - source.startIndex);
  return layers
    .toReversed()
    .reduce<PlacedNode>(
      (lifted, { value }) => at({ kind: 'unary', value }, source, [lifted]),
      placedWithSnippet(built, text),
    );
}
