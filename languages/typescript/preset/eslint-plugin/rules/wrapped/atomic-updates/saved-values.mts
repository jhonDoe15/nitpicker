import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';

const { DefinitionType } = TSESLint.Scope;

export function savedValues(variable: TSESLint.Scope.Variable): TSESTree.Node[] | undefined {
  const values: TSESTree.Node[] = [];
  const names = new Set<TSESTree.Node>(variable.defs.map((definition) => definition.name));
  for (const definition of variable.defs) {
    const { node } = definition;
    if (
      definition.type !== DefinitionType.Variable ||
      node.type !== AST_NODE_TYPES.VariableDeclarator ||
      node.id !== definition.name
    ) {
      return undefined;
    }
    if (node.init !== null) {
      values.push(node.init);
    }
  }
  for (const reference of variable.references) {
    if (!reference.isWrite() || names.has(reference.identifier)) {
      continue;
    }
    const holder = reference.identifier.parent;
    if (
      holder?.type !== AST_NODE_TYPES.AssignmentExpression ||
      holder.left !== reference.identifier ||
      holder.operator !== '='
    ) {
      return undefined;
    }
    values.push(holder.right);
  }
  return values;
}
