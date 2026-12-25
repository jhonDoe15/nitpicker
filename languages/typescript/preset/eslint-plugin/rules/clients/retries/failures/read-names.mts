import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { findVariable } from '../../../analysis/constant-resolution.mts';
import { descendants } from '../../../loops/shapes/loop-shapes.mts';
import type { Context } from '../../../security/security-values.mts';
import { contains } from '../../../analysis/ancestry/ancestry.mts';
import { isFunction } from '../../../typed/syntax-views.mts';

const MAX_STEPS = 4;

function isKeyOnly(node: TSESTree.Identifier): boolean {
  const { parent } = node;
  const isKey = parent.type === AST_NODE_TYPES.Property && parent.key === node && !parent.computed;
  const isMember =
    parent.type === AST_NODE_TYPES.MemberExpression && parent.property === node && !parent.computed;
  return isKey || isMember;
}

export function everyNode(context: Context, root: TSESTree.Node): TSESTree.Node[] {
  return descendants(root, context.sourceCode.visitorKeys, () => false);
}

export function within(context: Context, root: TSESTree.Node): TSESTree.Node[] {
  return descendants(root, context.sourceCode.visitorKeys, isFunction);
}

export function namesReadBy(context: Context, root: TSESTree.Node): TSESTree.Identifier[] {
  return everyNode(context, root)
    .filter((node) => node.type === AST_NODE_TYPES.Identifier)
    .filter((node) => !isKeyOnly(node));
}

function givenValues(context: Context, name: TSESTree.Identifier): TSESTree.Node[] {
  const variable = findVariable(context, name, name.name);
  const written = (variable?.references ?? []).map(({ identifier }) => identifier.parent);
  const assigned = written.flatMap((parent) =>
    parent.type === AST_NODE_TYPES.AssignmentExpression &&
    parent.left.type === AST_NODE_TYPES.Identifier &&
    parent.left.name === name.name
      ? [parent.right]
      : [],
  );
  const declared = (variable?.defs ?? []).flatMap(({ node }) =>
    node.type === AST_NODE_TYPES.VariableDeclarator && node.init !== null ? [node.init] : [],
  );
  return [...declared, ...assigned];
}

export function isDefinedIn(context: Context, node: TSESTree.Node, source: TSESTree.Node): boolean {
  const definitions =
    node.type === AST_NODE_TYPES.Identifier
      ? (findVariable(context, node, node.name)?.defs ?? [])
      : [];
  return definitions.some((definition) => contains(source, definition.name));
}

export function readsAny(
  context: Context,
  root: TSESTree.Node,
  sources: readonly TSESTree.Node[],
): boolean {
  const reached = new Map([[root, 1]]);
  for (const [value, step] of reached) {
    const names = namesReadBy(context, value);
    if (names.some((name) => sources.some((source) => isDefinedIn(context, name, source)))) {
      return true;
    }
    const given = step < MAX_STEPS ? names.flatMap((name) => givenValues(context, name)) : [];
    for (const next of given.filter((each) => !reached.has(each))) {
      reached.set(next, step + 1);
    }
  }
  return false;
}
