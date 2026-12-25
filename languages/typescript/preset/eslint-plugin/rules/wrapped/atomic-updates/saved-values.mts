import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import type { SourceCode } from '../../typed/node-views.mts';
import { variableNamed } from '../../analysis/ancestry/ancestry.mts';

const { DefinitionType } = TSESLint.Scope;

function declaredValues(variable: TSESLint.Scope.Variable): TSESTree.Node[] | undefined {
  const values: TSESTree.Node[] = [];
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
  return values;
}

function assignedValue(
  identifier: TSESTree.Identifier | TSESTree.JSXIdentifier,
): TSESTree.Node | undefined {
  const holder = identifier.parent;
  return holder.type === AST_NODE_TYPES.AssignmentExpression &&
    holder.left === identifier &&
    holder.operator === '='
    ? holder.right
    : undefined;
}

function savedValues(variable: TSESLint.Scope.Variable): TSESTree.Node[] | undefined {
  const values = declaredValues(variable);
  const names = new Set<TSESTree.Node>(variable.defs.map((definition) => definition.name));
  for (const reference of variable.references) {
    if (!reference.isWrite() || names.has(reference.identifier)) {
      continue;
    }
    const value = assignedValue(reference.identifier);
    if (values === undefined || value === undefined) {
      return undefined;
    }
    values.push(value);
  }
  return values;
}

export function savedValuesOf(
  sourceCode: SourceCode,
  saved: TSESTree.Identifier,
): TSESTree.Node[] | undefined {
  const variable = variableNamed(sourceCode, saved);
  return variable === undefined ? undefined : savedValues(variable);
}
