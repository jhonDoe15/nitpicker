import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { lastOf } from '../../../../../../../shared/lists/lists.mts';
import { followedChain } from '../../analysis/globals/value-chain.mts';
import { nameOf, type SourceCode } from '../../typed/node-views.mts';
import { variableNamed } from '../../analysis/ancestry/ancestry.mts';
import { unwrapped } from '../../typed/syntax-views.mts';

const MAX_ALIASES = 8;

export function propertyName(member: TSESTree.Node): string | undefined {
  return member.type === AST_NODE_TYPES.MemberExpression && !member.computed
    ? nameOf(member.property)
    : undefined;
}

function isNeverReassigned(
  variable: TSESLint.Scope.Variable,
  definition: TSESLint.Scope.Definitions.VariableDefinition,
): boolean {
  return (
    definition.parent.kind === 'const' ||
    variable.references.every((reference) => !reference.isWrite() || reference.init)
  );
}

export function constInitOf(
  sourceCode: SourceCode,
  node: TSESTree.Node,
): TSESTree.Node | undefined {
  const variable =
    node.type === AST_NODE_TYPES.Identifier ? variableNamed(sourceCode, node) : undefined;
  return variable === undefined ? undefined : constantValue(variable);
}

function constantValue(variable: TSESLint.Scope.Variable): TSESTree.Node | undefined {
  const [definition] = variable.defs;
  const isConstant =
    variable.defs.length === 1 &&
    definition?.type === TSESLint.Scope.DefinitionType.Variable &&
    definition.node.id.type === AST_NODE_TYPES.Identifier &&
    isNeverReassigned(variable, definition);
  return isConstant && definition.node.init ? unwrapped(definition.node.init) : undefined;
}

export function aliasChain(sourceCode: SourceCode, node: TSESTree.Node): TSESTree.Node[] {
  return followedChain(
    unwrapped(node),
    (current) => constInitOf(sourceCode, current),
    MAX_ALIASES + 1,
  );
}

export function aliasTarget(sourceCode: SourceCode, node: TSESTree.Node): TSESTree.Node {
  return lastOf(aliasChain(sourceCode, node), node);
}
