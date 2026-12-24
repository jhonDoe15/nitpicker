import { TSESLint, type AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { findVariable, resolveConstant, type SourceContext } from '../constant-resolution.mts';
import { wrappedExpression } from '../../typed/syntax-views.mts';

type VariableDefinition = TSESLint.Scope.Definitions.VariableDefinition;

const { DefinitionType } = TSESLint.Scope;

export function resolvedThrough(
  context: SourceContext,
  node: TSESTree.Node | undefined,
  kinds: readonly AST_NODE_TYPES[],
): TSESTree.Node | undefined {
  const pending = [resolveConstant(context, node)];
  for (const current of pending) {
    const inner = current === undefined ? undefined : wrappedExpression(current, kinds);
    if (inner !== undefined) {
      pending.push(resolveConstant(context, inner));
    }
  }
  return pending.at(-1);
}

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
