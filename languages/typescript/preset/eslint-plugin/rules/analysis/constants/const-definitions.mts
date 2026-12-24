import { TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { findVariable, type SourceContext } from '../constant-resolution.mts';

type VariableDefinition = TSESLint.Scope.Definitions.VariableDefinition;

const { DefinitionType } = TSESLint.Scope;

export function constDefinition(
  context: SourceContext,
  node: TSESTree.Identifier,
): VariableDefinition | undefined {
  const variable = findVariable(context, node, node.name);
  const definition = variable?.defs.length === 1 ? variable.defs[0] : undefined;
  return definition?.type === DefinitionType.Variable && definition.parent.kind === 'const'
    ? definition
    : undefined;
}
