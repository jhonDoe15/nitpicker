import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { variableNamed } from '../../../typed/node-views.mts';
import { unwrapOf } from '../../../typed/syntax-views.mts';
import { hasUnsafeObjectReferences, type ListingScope } from '../listed-entry-sources.mts';

type Key = readonly (string | TSESLint.Scope.Variable)[];

const { DefinitionType } = TSESLint.Scope;

const WRAPPER_KINDS = [
  AST_NODE_TYPES.AwaitExpression,
  AST_NODE_TYPES.TSAsExpression,
  AST_NODE_TYPES.TSNonNullExpression,
  AST_NODE_TYPES.TSSatisfiesExpression,
  AST_NODE_TYPES.ChainExpression,
];

export function inner(expression: TSESTree.Node): TSESTree.Node {
  return unwrapOf(expression, WRAPPER_KINDS);
}

export function isUnreassigned(variable: TSESLint.Scope.Variable): boolean {
  const writes = variable.references.filter((reference) => reference.isWrite()).length;
  return writes <= (variable.defs.at(0)?.type === DefinitionType.Parameter ? 0 : 1);
}

function variableKey(
  scope: ListingScope,
  node: TSESTree.Identifier,
  names: readonly string[],
): Key | undefined {
  const variable = variableNamed(scope.sourceCode, node);
  const stable =
    variable !== undefined &&
    isUnreassigned(variable) &&
    (names.length === 0 || !hasUnsafeObjectReferences(variable));
  return stable ? [variable, ...names.toReversed()] : undefined;
}

function textKey(node: TSESTree.Node, names: readonly string[]): Key | undefined {
  return node.type === AST_NODE_TYPES.Literal &&
    typeof node.value === 'string' &&
    names.length === 0
    ? [node.type, node.value]
    : undefined;
}

export function stableKey(scope: ListingScope, expression: TSESTree.Node): Key | undefined {
  const names: string[] = [];
  const chain = [expression];
  for (const current of chain) {
    const node = inner(current);
    if (node.type === AST_NODE_TYPES.Identifier) {
      return variableKey(scope, node, names);
    }
    if (node.type !== AST_NODE_TYPES.MemberExpression || node.computed) {
      return textKey(node, names);
    }
    names.push(node.property.name);
    chain.push(node.object);
  }
  return undefined;
}

export function sameKey(left: Key | undefined, right: Key | undefined): boolean {
  return (
    left !== undefined &&
    right !== undefined &&
    left.length === right.length &&
    left.every((part, index) => part === right[index])
  );
}
