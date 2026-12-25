import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { referencesOf, type SourceContext } from '../../analysis/constant-resolution.mts';
import { functionBinding } from '../../typed/node-views.mts';
import { contains } from '../../analysis/ancestry/ancestry.mts';
import type { FileFunction } from '../graph/file-calls.mts';

function declaredName({ node }: FileFunction): TSESTree.Identifier | undefined {
  if (node.type === AST_NODE_TYPES.FunctionDeclaration) {
    return node.parent.type === AST_NODE_TYPES.Program ? functionBinding(node) : undefined;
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
  const uses = referencesOf(context, name, name.name)
    .filter((reference) => !reference.init)
    .map((reference): TSESTree.Node => reference.identifier);
  return (
    uses.length > 0 &&
    uses.every(
      (use) =>
        use.parent?.type === AST_NODE_TYPES.CallExpression &&
        use.parent.callee === use &&
        contains(guarded.node, use),
    )
  );
}
