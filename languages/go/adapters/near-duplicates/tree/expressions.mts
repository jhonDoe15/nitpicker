import type { Node } from 'web-tree-sitter';
import type {
  PlacedNode,
  ShapeNode,
} from '../../../../../shared/near-duplicates/tree-sitter/shape-types.mts';
import type { GoContext, GoConverters } from '../types/go-types.mts';
import {
  NONE,
  at,
  codeChildren,
  expression,
  field,
  namedType,
  listItems,
  literal,
  numberText,
  operatorOf,
  required,
  typeNode,
} from './nodes.mts';
import { chainOf } from '../../../../../shared/near-duplicates/tree-sitter/shape-views.mts';
import { chainEnd } from '../../../../../shared/traversal.mts';
import { parametersOf } from './signature.mts';

const NAME = 'name';
const INDEX = 'index';
const TYPE = 'type';
const OPERAND = 'operand';
const DEREF = 'deref';

const NUMBER_KIND = 'number';
const RECEIVE = '<-recv';
const SEND = '<-send';
const BASIC_TYPES =
  /^(?:bool|string|byte|rune|u?int(?:8|16|32|64)?|uintptr|float(?:32|64)|complex(?:64|128))$/u;
const UNARY_RENAMES = new Map([['^', '~']]);

function operation(source: Node, context: GoContext): PlacedNode {
  return at({ kind: 'binary', value: operatorOf(source) }, source, [
    context.get(field(source, 'left')),
    context.get(field(source, 'right')),
  ]);
}

export function channelCall(
  operation: string,
  source: Node,
  children: readonly ShapeNode[],
): PlacedNode {
  const callee = {
    ...at(NAME, source),
    kind: NAME,
    binding: 'free',
    value: operation,
    text: operation,
  };
  return at('call', source, [callee, ...children]);
}

function unary(source: Node, context: GoContext): ShapeNode {
  const operand = context.get(field(source, OPERAND));
  const operator = operatorOf(source);
  if (operator === '<-') {
    return channelCall(RECEIVE, source, [operand]);
  }
  if (operator === '&') {
    return expression('address', source, [operand]);
  }
  if (operator === '*') {
    return at(INDEX, source, [
      operand,
      at({ kind: 'literal', literal: DEREF, value: '*' }, source),
    ]);
  }
  return at({ kind: 'unary', value: UNARY_RENAMES.get(operator ?? '') ?? operator }, source, [
    operand,
  ]);
}

function argumentsOf(source: Node, context: GoContext): ShapeNode[] {
  return listItems(field(source, 'arguments')).map((argument) => context.get(argument));
}

function isBasicTypeName({ kind, binding, value, text = '' }: ShapeNode): boolean {
  return kind === NAME && binding === 'free' && value === text && BASIC_TYPES.test(text);
}

function dereferenced({ kind, children: [operand, pointer] }: ShapeNode): ShapeNode | undefined {
  return kind === INDEX && pointer?.literal === DEREF ? operand : undefined;
}

function convertedType(callee: ShapeNode, context: GoContext): string | undefined {
  const pointed = chainOf(callee, dereferenced);
  const named = chainEnd(callee, dereferenced);
  const [owner = NONE] = named.children;
  const stars = '*'.repeat(pointed.length - 1);
  if (isBasicTypeName(named) || context.isPackageType(named)) {
    return `${stars}${String(named.value)}`;
  }
  return stars !== '' && named.kind === 'member' && context.isImport(owner)
    ? `${stars}${String(owner.value)}#${String(named.value)}`
    : undefined;
}

function call(source: Node, context: GoContext): PlacedNode {
  const callee = context.get(field(source, 'function'));
  const args = argumentsOf(source, context);
  const type = args.length === 1 ? convertedType(callee, context) : undefined;
  if (type !== undefined) {
    return expression('cast', source, [namedType(type, source), ...args]);
  }
  return at('call', source, [callee, ...args]);
}

function optional(source: Node, name: string, context: GoContext): ShapeNode {
  const part = field(source, name);
  return part === undefined ? NONE : context.get(part);
}

function slice(source: Node, context: GoContext): PlacedNode {
  return expression('slice', source, [
    context.get(field(source, OPERAND)),
    optional(source, 'start', context),
    optional(source, 'end', context),
    optional(source, 'capacity', context),
  ]);
}

function elements(source: Node, context: GoContext): ShapeNode[] {
  return listItems(source).map((element) => context.get(element));
}

function literalValue(source: Node, context: GoContext): PlacedNode {
  return expression('composite', source, [NONE, ...elements(source, context)]);
}

function composite(source: Node, context: GoContext): PlacedNode {
  const body = field(source, 'body');
  return expression('composite', source, [
    typeNode(field(source, TYPE)),
    ...(body === undefined ? [] : elements(body, context)),
  ]);
}

function funcLiteral(source: Node, context: GoContext): PlacedNode {
  const body = context.get(field(source, 'body'));
  return at('lambda', source, [parametersOf(source, context), body]);
}

function wrapped(source: Node, context: GoContext): ShapeNode {
  return context.get(codeChildren(source)[0]);
}

const TYPE_SYNTAX = [
  'type_identifier',
  'qualified_type',
  'generic_type',
  'pointer_type',
  'array_type',
  'slice_type',
  'map_type',
  'channel_type',
  'function_type',
  'struct_type',
  'interface_type',
  'parenthesized_type',
];

const TYPE_ARGUMENTS: GoConverters = Object.fromEntries(
  TYPE_SYNTAX.map((kind) => [kind, (source: Node) => typeNode(source)]),
);

export const EXPRESSIONS: GoConverters = {
  ...TYPE_ARGUMENTS,
  identifier: (source, context) => context.name(source),
  true: literal('boolean'),
  false: literal('boolean'),
  nil: literal('null', () => 'null'),
  int_literal: literal(NUMBER_KIND, numberText),
  float_literal: literal(NUMBER_KIND, numberText),
  rune_literal: literal('char'),
  interpreted_string_literal: literal('string'),
  raw_string_literal: literal('string'),
  parenthesized_expression: wrapped,
  selector_expression: (source, context) =>
    at({ kind: 'member', value: required(source, 'field').text }, source, [
      context.get(field(source, OPERAND)),
    ]),
  call_expression: call,
  index_expression: (source, context) =>
    at(INDEX, source, [context.get(field(source, OPERAND)), context.get(field(source, INDEX))]),
  slice_expression: slice,
  type_assertion_expression: (source, context) =>
    expression('assert', source, [
      typeNode(field(source, TYPE)),
      context.get(field(source, OPERAND)),
    ]),
  type_conversion_expression: (source, context) =>
    expression('cast', source, [
      typeNode(field(source, TYPE)),
      context.get(field(source, OPERAND)),
    ]),
  composite_literal: composite,
  literal_value: literalValue,
  keyed_element: (source, context) =>
    expression('key', source, [
      context.get(field(source, 'key')),
      context.get(field(source, 'value')),
    ]),
  literal_element: wrapped,
  variadic_argument: (source, context) => expression('spread', source, [wrapped(source, context)]),
  func_literal: funcLiteral,
  unary_expression: unary,
  binary_expression: operation,
};

export { SEND };
