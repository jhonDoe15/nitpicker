import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import {
  findVariable,
  resolveConstant,
  stringValue,
  type SourceContext,
} from '../../analysis/constant-resolution.mts';
import { isChanged } from '../../analysis/mutations/changed-uses.mts';
import { unwrapped } from '../../security/security-values.mts';
import { isNode } from '../../typed/node-views.mts';

type Node = TSESTree.Node;

function isRawLiteral(node: Node): boolean {
  return (
    node.type === AST_NODE_TYPES.TaggedTemplateExpression &&
    node.quasi.expressions.length === 0 &&
    node.tag.type === AST_NODE_TYPES.MemberExpression &&
    node.tag.object.type === AST_NODE_TYPES.Identifier &&
    node.tag.object.name === 'String' &&
    node.tag.property.type === AST_NODE_TYPES.Identifier &&
    node.tag.property.name === 'raw'
  );
}

function isWritten(context: SourceContext, node: Node): boolean {
  const value = tableOf(context, node);
  return stringValue(value) !== undefined || isRawLiteral(value);
}

function tableOf(context: SourceContext, node: Node): Node {
  return unwrapped(resolveConstant(context, unwrapped(node)));
}

function isObjectEntry(context: SourceContext, node: TSESTree.MemberExpression): boolean {
  const table = tableOf(context, node.object);
  return (
    !isChanged(context, node.object) &&
    table.type === AST_NODE_TYPES.ObjectExpression &&
    table.properties.length > 0 &&
    table.properties.every(
      (property) => property.type === AST_NODE_TYPES.Property && isWritten(context, property.value),
    )
  );
}

function callbackIterated(
  holder: TSESTree.ArrowFunctionExpression,
  pattern: TSESTree.ArrayPattern,
): Node | undefined {
  const call = holder.parent;
  if (
    call.type !== AST_NODE_TYPES.CallExpression ||
    call.callee.type !== AST_NODE_TYPES.MemberExpression
  ) {
    return undefined;
  }
  const { object, property } = call.callee;
  const reducing =
    property.type === AST_NODE_TYPES.Identifier && property.name.startsWith('reduce');
  return holder.params[reducing ? 1 : 0] === pattern ? object : undefined;
}

function iteratedBy(pattern: TSESTree.ArrayPattern): Node | undefined {
  const holder = pattern.parent;
  if (holder.type === AST_NODE_TYPES.VariableDeclarator) {
    const loop = holder.parent.parent;
    return loop.type === AST_NODE_TYPES.ForOfStatement ? loop.right : undefined;
  }
  return holder.type === AST_NODE_TYPES.ArrowFunctionExpression
    ? callbackIterated(holder, pattern)
    : undefined;
}

function hasWrittenColumn(context: SourceContext, iterated: Node, index: number): boolean {
  const table = tableOf(context, iterated);
  return (
    !isChanged(context, iterated) &&
    table.type === AST_NODE_TYPES.ArrayExpression &&
    table.elements.length > 0 &&
    table.elements.every(
      (row) =>
        row?.type === AST_NODE_TYPES.ArrayExpression &&
        row.elements
          .slice(index, index + 1)
          .some((entry) => isNode(entry) && isWritten(context, entry)),
    )
  );
}

function isRowValue(context: SourceContext, node: TSESTree.Identifier): boolean {
  const name: Node | undefined = findVariable(context, node, node.name)?.defs[0]?.name;
  const pattern = name?.parent;
  if (pattern?.type !== AST_NODE_TYPES.ArrayPattern) {
    return false;
  }
  const index = pattern.elements.findIndex((element) => element === name);
  const iterated = iteratedBy(pattern);
  return iterated !== undefined && hasWrittenColumn(context, iterated, index);
}

export function isAuthoredText(context: SourceContext, node: Node): boolean {
  const value = tableOf(context, node);
  if (isRawLiteral(value)) {
    return true;
  }
  if (value.type === AST_NODE_TYPES.MemberExpression) {
    return isObjectEntry(context, value);
  }
  return value.type === AST_NODE_TYPES.Identifier && isRowValue(context, value);
}
