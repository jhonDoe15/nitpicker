import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type { SourceCode } from '../../../../typed/node-views.mts';
import { variableNamed } from '../../../../analysis/ancestry/ancestry.mts';
import { memberName, outerOf } from '../../repeated-runs.mts';

export type Step = {
  readonly member: TSESTree.MemberExpression;
  readonly name: string | undefined;
};

export function stepAbove(node: TSESTree.Node): Step | undefined {
  const outer = outerOf(node);
  const { parent } = outer;
  return parent?.type === AST_NODE_TYPES.MemberExpression && parent.object === outer
    ? { member: parent, name: memberName(parent) }
    : undefined;
}

export type Held = { readonly reference: TSESTree.Node; readonly path: readonly string[] };

function patternAlias(
  pattern: TSESTree.ObjectPattern,
  [name, ...path]: readonly string[],
): { alias: TSESTree.Node; path: readonly string[] } | undefined {
  const property = pattern.properties.find(
    (entry): entry is TSESTree.Property =>
      entry.type === AST_NODE_TYPES.Property &&
      entry.key.type === AST_NODE_TYPES.Identifier &&
      entry.key.name === name,
  );
  return property && { alias: property.value, path };
}

function declarationAlias(
  parent: TSESTree.VariableDeclarator,
  path: readonly string[],
): { alias: TSESTree.Node; path: readonly string[] } | undefined {
  return parent.id.type === AST_NODE_TYPES.ObjectPattern
    ? patternAlias(parent.id, path)
    : undefined;
}

function spreadCopy(parent: TSESTree.Node | undefined): TSESTree.Node | undefined {
  const holder = parent?.type === AST_NODE_TYPES.SpreadElement ? parent.parent : undefined;
  const declarator = holder?.type === AST_NODE_TYPES.ObjectExpression ? holder.parent : undefined;
  return declarator?.type === AST_NODE_TYPES.VariableDeclarator ? declarator.id : undefined;
}

function aliasOf({ reference, path }: Held) {
  const outer = outerOf(reference);
  const { parent } = outer;
  if (parent?.type === AST_NODE_TYPES.VariableDeclarator && parent.init === outer) {
    return declarationAlias(parent, path);
  }
  const alias = spreadCopy(parent);
  return alias && { alias, path };
}

export function aliasedReferences(sourceCode: SourceCode, held: Held): Held[] {
  const found = aliasOf(held);
  if (found?.alias.type !== AST_NODE_TYPES.Identifier) {
    return [];
  }
  return [variableNamed(sourceCode, found.alias)]
    .filter((variable) => variable !== undefined)
    .flatMap((variable) => variable.references)
    .filter((reference) => !(reference.init || reference.isWrite()))
    .map(({ identifier }) => ({ reference: identifier, path: found.path }));
}
