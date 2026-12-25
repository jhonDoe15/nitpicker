import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { findVariable } from '../../analysis/constant-resolution.mts';
import type { Context } from '../../security/security-values.mts';
import { hasArrayType, hasOnlyTypeFlags } from '../../support/checked-types.mts';
import { chainOf } from '../../../../../../../shared/traversal.mts';
import { contains } from '../../analysis/ancestry/ancestry.mts';
import { calleeName, TYPE_WRAPPERS, wrappedExpression } from '../../typed/syntax-views.mts';
import { ts } from '../../typed/typescript-views.mts';
import { intoFunctions } from '../repeats/polling-loops.mts';
import { descendants, type EnclosingLoop } from '../shapes/loop-shapes.mts';

type Variable = TSESLint.Scope.Variable;
type Holder = { readonly target: TSESTree.Node; readonly value: TSESTree.Node };

const ONE_ITEM_METHODS = new Set([
  'at',
  'find',
  'findLast',
  'findIndex',
  'indexOf',
  'pop',
  'shift',
]);
const LIST_METHODS = new Set([
  'map',
  'filter',
  'flat',
  'flatMap',
  'slice',
  'concat',
  'sort',
  'toSorted',
  'reverse',
  'toReversed',
  'entries',
  'values',
  'keys',
  'join',
]);
const LIST_PROPERTIES = new Set(['items', 'rows', 'records', 'entries', 'values', 'ids', 'data']);
const MEASURES = /^(?:count|size|length|sum|total|first|last|find|pick)/iu;
const HOLDERS = new Set<string>([
  AST_NODE_TYPES.SpreadElement,
  AST_NODE_TYPES.ArrayExpression,
  AST_NODE_TYPES.ObjectExpression,
  AST_NODE_TYPES.LogicalExpression,
]);
const SCALARS =
  ts.TypeFlags.StringLike |
  ts.TypeFlags.NumberLike |
  ts.TypeFlags.BooleanLike |
  ts.TypeFlags.BigIntLike;

export function isText(context: Context, node: TSESTree.Node): boolean {
  return hasOnlyTypeFlags(context, node, ts.TypeFlags.StringLike);
}

function isWrapped(node: TSESTree.Node, parent: TSESTree.Node): boolean {
  return wrappedExpression(parent, TYPE_WRAPPERS) === node;
}

function calledMember(member: TSESTree.Node): TSESTree.CallExpression | undefined {
  const { parent } = member;
  return parent?.type === AST_NODE_TYPES.CallExpression && parent.callee === member
    ? parent
    : undefined;
}

function isListProperty(member: TSESTree.MemberExpression, context: Context): boolean {
  return (
    !member.computed &&
    (LIST_PROPERTIES.has(calleeName(member)) || hasArrayType(context, member, false) === 'yes')
  );
}

function wholeParent(node: TSESTree.Node, context: Context): TSESTree.Node | undefined {
  const { parent } = node;
  if (parent === undefined || isWrapped(node, parent)) {
    return parent;
  }
  if (parent.type !== AST_NODE_TYPES.MemberExpression || parent.object !== node) {
    return undefined;
  }
  const called = calledMember(parent);
  if (called !== undefined) {
    return ONE_ITEM_METHODS.has(calleeName(parent)) ? undefined : called;
  }
  return isListProperty(parent, context) ? parent : undefined;
}

export function isWholePart(identifier: TSESTree.Node, context: Context): boolean {
  const reached = chainOf<TSESTree.Node>(identifier, (node) => wholeParent(node, context)).at(-1);
  const parent = reached?.parent;
  return !(parent?.type === AST_NODE_TYPES.MemberExpression && parent.object === reached);
}

function takesWhole(
  call: TSESTree.CallExpression | TSESTree.NewExpression,
  node: TSESTree.Node,
  context: Context,
): boolean {
  return (
    call.arguments.some((argument) => argument === node) &&
    !MEASURES.test(calleeName(call.callee)) &&
    !hasOnlyTypeFlags(context, call, SCALARS)
  );
}

function isHeldBy(node: TSESTree.Node, parent: TSESTree.Node): boolean {
  return (
    HOLDERS.has(parent.type) ||
    isWrapped(node, parent) ||
    (parent.type === AST_NODE_TYPES.Property && parent.value === node) ||
    (parent.type === AST_NODE_TYPES.ConditionalExpression && parent.test !== node)
  );
}

function listRead(member: TSESTree.MemberExpression, context: Context): TSESTree.Node | undefined {
  const called = LIST_METHODS.has(calleeName(member)) ? calledMember(member) : undefined;
  return called ?? (isListProperty(member, context) ? member : undefined);
}

function madeFrom(node: TSESTree.Node, context: Context): TSESTree.Node | undefined {
  const { parent } = node;
  if (parent === undefined || isHeldBy(node, parent)) {
    return parent;
  }
  if (parent.type === AST_NODE_TYPES.MemberExpression && parent.object === node) {
    return listRead(parent, context);
  }
  return (parent.type === AST_NODE_TYPES.CallExpression ||
    parent.type === AST_NODE_TYPES.NewExpression) &&
    takesWhole(parent, node, context)
    ? parent
    : undefined;
}

function holderOf(node: TSESTree.Node): Holder | undefined {
  if (node.type === AST_NODE_TYPES.VariableDeclarator && node.init !== null) {
    return { target: node.id, value: node.init };
  }
  return node.type === AST_NODE_TYPES.AssignmentExpression && node.operator === '='
    ? { target: node.left, value: node.right }
    : undefined;
}

export function isMadeFrom(value: TSESTree.Node, part: TSESTree.Node, context: Context): boolean {
  return (
    contains(value, part) &&
    chainOf<TSESTree.Node>(part, (node) =>
      node === value ? undefined : madeFrom(node, context),
    ).at(-1) === value
  );
}

function holdsPart({ value }: Holder, parts: ReadonlySet<Variable>, context: Context): boolean {
  return [...parts].some((variable) =>
    variable.references.some(({ identifier }) => isMadeFrom(value, identifier, context)),
  );
}

function filledVariable(
  node: TSESTree.Node,
  parts: ReadonlySet<Variable>,
  context: Context,
): Variable | undefined {
  const holder = holderOf(node);
  return holder?.target.type === AST_NODE_TYPES.Identifier && holdsPart(holder, parts, context)
    ? findVariable(context, node, holder.target.name)
    : undefined;
}

export function withMadeValues(
  parts: readonly Variable[],
  found: EnclosingLoop,
  context: Context,
): readonly Variable[] {
  const known = new Set(parts);
  if (known.size === 0) {
    return parts;
  }
  const { body } = found.callback ?? found.loop;
  for (const node of descendants(body, context.sourceCode.visitorKeys, intoFunctions)) {
    const variable = filledVariable(node, known, context);
    if (variable !== undefined) {
      known.add(variable);
    }
  }
  return [...known];
}
