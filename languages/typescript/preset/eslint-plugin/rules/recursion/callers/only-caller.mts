import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { findVariable, type SourceContext } from '../../analysis/constant-resolution.mts';
import { contains } from '../../typed/node-views.mts';
import type { FileFunction } from '../graph/file-calls.mts';

function declaredName({ node }: FileFunction): TSESTree.Identifier | undefined {
  if (node.type === AST_NODE_TYPES.FunctionDeclaration) {
    return node.parent.type === AST_NODE_TYPES.Program ? (node.id ?? undefined) : undefined;
  }
  const declarator = node.parent;
  return declarator.type === AST_NODE_TYPES.VariableDeclarator &&
    declarator.id.type === AST_NODE_TYPES.Identifier &&
    declarator.parent.parent.type === AST_NODE_TYPES.Program
    ? declarator.id
    : undefined;
}

export function isCalledOnlyBy(
  context: SourceContext,
  entry: FileFunction,
  guarded: FileFunction,
): boolean {
  const name = declaredName(entry);
  if (name === undefined) {
    return false;
  }
  const uses = (findVariable(context, name, name.name)?.references ?? [])
    .filter((reference) => !reference.init)
    .map((reference) => reference.identifier as TSESTree.Node);
  const calls = uses.every((use) => {
    const { parent } = use;
    return parent?.type === AST_NODE_TYPES.CallExpression && parent.callee === use;
  });
  return (
    calls &&
    uses.some((use) => contains(guarded.node, use)) &&
    uses.every((use) => contains(guarded.node, use) || contains(entry.node, use))
  );
}
