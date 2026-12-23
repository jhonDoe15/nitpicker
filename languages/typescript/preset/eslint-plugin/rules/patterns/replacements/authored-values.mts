import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import {
  findVariable,
  resolveConstant,
  stringValue,
  type SourceContext,
} from '../../analysis/constant-resolution.mts';
import { unwrapped } from '../../security/security-values.mts';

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

function isWritten(context: SourceContext, node: Node | null | undefined): boolean {
  if (node === null || node === undefined) {
    return false;
  }
  const value = unwrapped(resolveConstant(context, unwrapped(node)));
  return stringValue(value) !== undefined || isRawLiteral(value);
}

function tableOf(context: SourceContext, node: Node): Node {
  return unwrapped(resolveConstant(context, unwrapped(node)));
}

function isObjectEntry(context: SourceContext, node: TSESTree.MemberExpression): boolean {
  const table = tableOf(context, node.object);
  return (
    table.type === AST_NODE_TYPES.ObjectExpression &&
    table.properties.every(
      (property) => property.type === AST_NODE_TYPES.Property && isWritten(context, property.value),
    )
  );
}

function iteratedBy(pattern: TSESTree.ArrayPattern): Node | undefined {
  const holder = pattern.parent;
  if (holder.type === AST_NODE_TYPES.VariableDeclarator) {
    const loop = holder.parent.parent;
    return loop?.type === AST_NODE_TYPES.ForOfStatement ? loop.right : undefined;
  }
  const call = holder.parent;
  return holder.type === AST_NODE_TYPES.ArrowFunctionExpression &&
    call?.type === AST_NODE_TYPES.CallExpression &&
    call.callee.type === AST_NODE_TYPES.MemberExpression
    ? call.callee.object
    : undefined;
}

function isRowValue(context: SourceContext, node: TSESTree.Identifier): boolean {
  const name = findVariable(context, node, node.name)?.defs[0]?.name as Node | undefined;
  const pattern = name?.parent;
  if (pattern?.type !== AST_NODE_TYPES.ArrayPattern) {
    return false;
  }
  const index = pattern.elements.indexOf(name as TSESTree.DestructuringPattern);
  const iterated = iteratedBy(pattern);
  const table = iterated === undefined ? undefined : tableOf(context, iterated);
  return (
    table?.type === AST_NODE_TYPES.ArrayExpression &&
    table.elements.every(
      (row) =>
        row?.type === AST_NODE_TYPES.ArrayExpression && isWritten(context, row.elements[index]),
    )
  );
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
