import type { Node } from 'web-tree-sitter';
import type { KotlinContext, PlacedNode, ShapeNode } from '../jvm-types.mts';
import { at, codeChildren, present, required, typeNode } from '../tree/nodes.mts';
import { withSnippet } from '../../../../../shared/near-duplicates/unit-parts.mts';
import { isPrefix, liftingPrefix, operatorText } from './prefixes.mts';

function argumentOf(argument: Node, context: KotlinContext): ShapeNode {
  const parts = codeChildren(argument);
  const value = context.get(parts.at(-1));
  if (parts.length > 1) {
    return at({ kind: 'expression', value: `argument:${present(parts[0]).text}` }, argument, [
      value,
    ]);
  }
  return value;
}

function argumentsOf(parts: readonly Node[], context: KotlinContext): ShapeNode[] {
  return parts.flatMap((part) => {
    if (part.type === 'value_arguments') {
      return codeChildren(part).map((argument) => argumentOf(argument, context));
    }
    if (part.type === 'annotated_lambda') {
      const lambda = codeChildren(part).find((child) => child.type === 'lambda_literal');
      return [context.get(lambda)];
    }
    return [];
  });
}

function calleeOf(callee: Node, context: KotlinContext): ShapeNode {
  if (callee.type === 'identifier') {
    return context.method(callee.text, callee);
  }
  return context.get(callee);
}

const CALLEES = new Set(['identifier', 'navigation_expression']);

function prefixedOperand(callee: Node | undefined): Node | undefined {
  if (callee === undefined || !isPrefix(callee)) {
    return undefined;
  }
  const operand = required(callee, 'argument');
  return CALLEES.has(operand.type) ? operand : undefined;
}

function prefixedCall(
  source: Node,
  operand: Node,
  { parts, context }: { parts: readonly Node[]; context: KotlinContext },
): PlacedNode {
  const call = at('call', source, [calleeOf(operand, context), ...argumentsOf(parts, context)]);
  const text = source.text.slice(operand.startIndex - source.startIndex);
  return withSnippet(call, text);
}

export function callOf(source: Node, context: KotlinContext): PlacedNode {
  const [callee, ...parts] = codeChildren(source);
  const operand = prefixedOperand(callee);
  if (operand !== undefined && !parts.some((part) => part.type === 'type_arguments')) {
    const call = prefixedCall(source, operand, { parts, context });
    return at({ kind: 'unary', value: operatorText(present(callee)) }, source, [call]);
  }
  const typeArguments = parts.find((part) => part.type === 'type_arguments');
  const from = present(callee);
  const rest = argumentsOf(parts, context);
  const types = typeArguments === undefined ? [] : [typeNode(typeArguments)];
  const shape = calleeOf(from, context);
  function build(lifted: ShapeNode): PlacedNode {
    return at('call', source, [lifted, ...rest, ...types]);
  }
  return isPrefix(from) ? build(shape) : liftingPrefix(source, { child: from, shape }, build);
}
