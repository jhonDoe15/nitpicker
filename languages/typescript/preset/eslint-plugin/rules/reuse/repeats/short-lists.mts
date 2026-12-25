import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { resolveConstant, type SourceContext } from '../../analysis/constant-resolution.mts';
import { memberName } from '../../security/security-values.mts';
import { firstDeclarator } from '../../typed/syntax-views.mts';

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

type Needed = TSESTree.Node[] | undefined;

function needingNothing(holds: boolean): Needed {
  return holds ? [] : undefined;
}

function neededByArray({ elements }: TSESTree.ArrayExpression): Needed {
  return elements.length <= SHORT
    ? elements.flatMap((element) =>
        element?.type === AST_NODE_TYPES.SpreadElement ? [element.argument] : [],
      )
    : undefined;
}

function neededByFrom(context: SourceContext, source: TSESTree.Node): Needed {
  const length = propertyValue(source, 'length');
  return length === undefined ? [source] : needingNothing(isShortNumber(context, length));
}

function isShortArray(context: SourceContext, args: TSESTree.CallExpressionArgument[]): boolean {
  return args.length === 1 && isShortNumber(context, args[0]);
}

function neededByCall(context: SourceContext, call: TSESTree.CallExpression): Needed {
  const { callee } = call;
  if (isArrayName(callee)) {
    return needingNothing(isShortArray(context, call.arguments));
  }
  if (callee.type !== AST_NODE_TYPES.MemberExpression) {
    return undefined;
  }
  return neededByMember(context, call, callee);
}

function isObjectName(node: TSESTree.Node): boolean {
  return node.type === AST_NODE_TYPES.Identifier && node.name === 'Object';
}

function isShortSliceCall(
  context: SourceContext,
  call: TSESTree.CallExpression,
  method: string | undefined,
): boolean {
  return method === 'slice' && isShortSlice(context, call);
}

function neededByMember(
  context: SourceContext,
  call: TSESTree.CallExpression,
  callee: TSESTree.MemberExpression,
): Needed {
  const method = memberName(callee);
  const [first] = call.arguments;
  if (isObjectName(callee.object)) {
    return needingNothing(OBJECT_LISTS.has(method) && isShortEntries(context, first));
  }
  if (method === 'from' && isArrayName(callee.object) && first !== undefined) {
    return neededByFrom(context, first);
  }
  if (isShortSliceCall(context, call, method)) {
    return [];
  }
  return SAME_LENGTH.has(method) ? [callee.object] : undefined;
}

function neededLists(context: SourceContext, list: TSESTree.Node): Needed {
  const value = resolveConstant(context, list);
  if (value.type === AST_NODE_TYPES.ArrayExpression) {
    return neededByArray(value);
  }
  if (value.type === AST_NODE_TYPES.NewExpression && isArrayName(value.callee)) {
    return needingNothing(isShortArray(context, value.arguments));
  }
  return value.type === AST_NODE_TYPES.CallExpression ? neededByCall(context, value) : undefined;
}

export function isShortList(context: SourceContext, list: TSESTree.Node): boolean {
  const pending = new Set([list]);
  for (const current of pending) {
    const needed = neededLists(context, current);
    if (needed === undefined) {
      return false;
    }
    for (const each of needed) {
      pending.add(each);
    }
  }
  return true;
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
