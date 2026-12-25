import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { resolveConstant, type SourceContext } from '../../analysis/constant-resolution.mts';
import { memberName } from '../../security/security-values.mts';

const SHORT = 20;
const SAME_LENGTH = new Set<string | undefined>([
  'keys',
  'values',
  'entries',
  'fill',
  'map',
  'filter',
  'reverse',
  'slice',
]);
const OBJECT_LISTS = new Set<string | undefined>(['keys', 'values', 'entries']);
const ENDS_BELOW = new Set(['<', '<=']);
const ENDS_ABOVE = new Set(['>', '>=']);

function numberOf(context: SourceContext, node: TSESTree.Node | undefined): number | undefined {
  if (node === undefined) {
    return undefined;
  }
  const value = resolveConstant(context, node);
  return value.type === AST_NODE_TYPES.Literal && typeof value.value === 'number'
    ? value.value
    : undefined;
}

function isShortNumber(context: SourceContext, node: TSESTree.Node | undefined): boolean {
  const value = numberOf(context, node);
  return value !== undefined && value <= SHORT;
}

function propertyValue(node: TSESTree.Node, key: string): TSESTree.Node | undefined {
  if (node.type !== AST_NODE_TYPES.ObjectExpression) {
    return undefined;
  }
  for (const entry of node.properties) {
    if (
      entry.type === AST_NODE_TYPES.Property &&
      entry.key.type === AST_NODE_TYPES.Identifier &&
      entry.key.name === key
    ) {
      return entry.value;
    }
  }
  return undefined;
}

function isArrayName(node: TSESTree.Node): boolean {
  return node.type === AST_NODE_TYPES.Identifier && node.name === 'Array';
}

function lengthOf(context: SourceContext, list: TSESTree.ArrayExpression): number {
  return list.elements.reduce((total, element) => {
    if (element?.type !== AST_NODE_TYPES.SpreadElement) {
      return total + 1;
    }
    return total + (isShortList(context, element.argument) ? 1 : SHORT + 1);
  }, 0);
}

function isShortSlice(context: SourceContext, call: TSESTree.CallExpression): boolean {
  const [from, to] = call.arguments;
  const start = from === undefined ? 0 : numberOf(context, from);
  const end = numberOf(context, to);
  return start !== undefined && start >= 0 && end !== undefined && end - start <= SHORT;
}

function isShortEntries(context: SourceContext, node: TSESTree.Node | undefined): boolean {
  const value = node === undefined ? undefined : resolveConstant(context, node);
  return (
    value?.type === AST_NODE_TYPES.ObjectExpression &&
    value.properties.length <= SHORT &&
    value.properties.every((entry) => entry.type === AST_NODE_TYPES.Property)
  );
}

function isShortFrom(context: SourceContext, source: TSESTree.Node): boolean {
  const length = propertyValue(source, 'length');
  return length === undefined ? isShortList(context, source) : isShortNumber(context, length);
}

function isShortStatic(context: SourceContext, call: TSESTree.CallExpression): boolean | undefined {
  const { callee } = call;
  if (callee.type !== AST_NODE_TYPES.MemberExpression) {
    return undefined;
  }
  const method = memberName(callee);
  const [first] = call.arguments;
  if (callee.object.type === AST_NODE_TYPES.Identifier && callee.object.name === 'Object') {
    return OBJECT_LISTS.has(method) && isShortEntries(context, first);
  }
  return method === 'from' && isArrayName(callee.object) && first !== undefined
    ? isShortFrom(context, first)
    : undefined;
}

function isShortArray(context: SourceContext, args: TSESTree.CallExpressionArgument[]): boolean {
  return args.length === 1 && isShortNumber(context, args[0]);
}

function keepsShort(context: SourceContext, call: TSESTree.CallExpression): boolean {
  const { callee } = call;
  if (callee.type !== AST_NODE_TYPES.MemberExpression) {
    return false;
  }
  const method = memberName(callee);
  return (
    (method === 'slice' && isShortSlice(context, call)) ||
    (SAME_LENGTH.has(method) && isShortList(context, callee.object))
  );
}

function isShortCall(context: SourceContext, call: TSESTree.CallExpression): boolean {
  const known = isShortStatic(context, call);
  if (known !== undefined) {
    return known;
  }
  return isArrayName(call.callee)
    ? isShortArray(context, call.arguments)
    : keepsShort(context, call);
}

export function isShortList(context: SourceContext, list: TSESTree.Node): boolean {
  const value = resolveConstant(context, list);
  if (value.type === AST_NODE_TYPES.ArrayExpression) {
    return lengthOf(context, value) <= SHORT;
  }
  if (value.type === AST_NODE_TYPES.NewExpression && isArrayName(value.callee)) {
    return isShortArray(context, value.arguments);
  }
  return value.type === AST_NODE_TYPES.CallExpression && isShortCall(context, value);
}

function firstDeclarator(
  init: TSESTree.ForStatement['init'],
): TSESTree.VariableDeclarator | undefined {
  return init?.type === AST_NODE_TYPES.VariableDeclaration ? init.declarations[0] : undefined;
}

function boundsOf(
  context: SourceContext,
  { init, test }: TSESTree.ForStatement,
): { readonly start: number; readonly end: number; readonly operator: string } | undefined {
  const declarator = firstDeclarator(init);
  if (declarator === undefined || test?.type !== AST_NODE_TYPES.BinaryExpression) {
    return undefined;
  }
  const start = numberOf(context, declarator.init ?? undefined);
  const end = numberOf(context, test.right);
  return start === undefined || end === undefined
    ? undefined
    : { start, end, operator: test.operator };
}

export function isShortCount(context: SourceContext, loop: TSESTree.ForStatement): boolean {
  const bounds = boundsOf(context, loop);
  if (bounds === undefined) {
    return false;
  }
  const { start, end, operator } = bounds;
  return (
    (ENDS_BELOW.has(operator) && end - start <= SHORT) ||
    (ENDS_ABOVE.has(operator) && start - end <= SHORT)
  );
}
